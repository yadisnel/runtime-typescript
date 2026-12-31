//! Reads the calls of a function: what each one calls, by name, by the type of its receiver or by value, and the
//! accesses to members that run an accessor.

use rtc_swc::ast::{Callee, Class, Expr, ExprOrSpread, JSXElementName, MemberProp, TaggedTpl};
use rtc_types::intern::{Predicate, Type, TypeId, is_construct_key, well_known};
use rtc_types::lang_kinds::PUSH;

use crate::compat::given_by;
use crate::escape::facts::{holds_nothing, is_core_value, may_be_text};
use crate::escape::graph::{Label, Level, Reason, Var};
use crate::escape::lower::Lower;
use crate::escape::ops::{AllocationKind, Argument, CallOp, CalleeOp, Join, Member, Op};
use crate::model::{
    Body, ClassId, FunctionId, FunctionKind, Model, Named, Node, Param, callee_member, member_name, peel,
};
use crate::natives::{self, Arguments, Native, Returned};
use crate::served::FETCH;
use crate::templates;
use crate::uses::CallForm;
use crate::validated::{guard_of, guarded_argument, is_primitive};

/// The method that gives what `JSON.stringify` writes in place of an object.
const TO_JSON: &str = "toJSON";
/// The property with the word that the text of an object has.
const TO_STRING_TAG: &str = "[Symbol.toStringTag]";

impl<'p> Lower<'_, 'p> {
    /// The call `form`; the node of its result.
    pub fn call(&mut self, form: CallForm<'p>, node: Node, join: Join) -> Option<Var> {
        let is_unused = self.unused.take() == Some(node);
        if let CallForm::New(new) = form {
            let arguments = self.arguments(new.args.as_deref().unwrap_or_default());
            return Some(self.construct(&new.callee, arguments, node));
        }
        // An error class called without `new` makes an error too.
        if let CallForm::Call(call) = form
            && let Callee::Expr(callee) = &call.callee
            && matches!(self.model.named(self.file, callee), Some(Named::Class(_)))
        {
            let arguments = self.arguments(&call.args);
            return Some(self.construct(callee, arguments, node));
        }
        let (callee, arguments): (&'p Expr, _) = match form {
            CallForm::Call(call) => match &call.callee {
                Callee::Expr(callee) => (callee, call.args.as_slice()),
                Callee::Super(_) => {
                    self.super_with(&call.args, node);
                    return None;
                }
                Callee::Import(_) => return Some(self.global),
            },
            CallForm::Optional(call) => (&call.callee, call.args.as_slice()),
            CallForm::Tagged(tagged) => (&tagged.tag, &[][..]),
            CallForm::New(_) => return None,
        };
        let (callees, this) = self.callees(callee);
        let arguments = match form {
            CallForm::Tagged(tagged) => self.tagged_arguments(tagged),
            _ => self.arguments(arguments),
        };
        self.keep_guarded(callee, this, &arguments);
        let text = self.implied(callee, &arguments);
        let of_kinds = this.map(|this| self.calls_of_kinds(this, &arguments, node)).unwrap_or_default();
        // A callee of several function types passes its arguments through one signature.
        let ty = self.model.program.union_signature(self.file, node.span()).or_else(|| self.type_of(callee));
        self.keep_this(this, ty);
        let rest = if self.is_native_call(&callees, callee) { None } else { self.rest(&callees, ty) };
        let mut arguments = self.packed(arguments, rest, node);
        let result = self.result(&callees, node);
        let thrown = self.thrown_by(&callees, &mut arguments, result);
        if is_unused {
            self.push(Op::Unused(result));
        }
        let (named, member) = (self.named_environment(callee), Member::Value);
        self.push(Op::Call(CallOp { callees, this, named, arguments, rest, result, thrown, join, member }));
        for given in text.into_iter().chain(of_kinds) {
            self.push(Op::Flow(given, result));
        }
        Some(result)
    }

    /// Whether a call gives the text of a value that holds nothing, as `String(4)`: no method of the value runs, so
    /// what `String` throws for the objects of other calls does not come from this one.
    fn is_text_of_bare(&self, callees: &[CalleeOp], arguments: &[Argument]) -> bool {
        let [CalleeOp::Functions(ids)] = callees else { return false };
        let is_bare = |argument: &Argument| !argument.spread && holds_nothing(self.model, argument.ty);
        ids.len() == 1 && self.facts.gives_text(ids[0]) && arguments.iter().all(is_bare)
    }

    /// Where what a call throws goes. The text of a value that holds nothing throws nothing of the program, and keeps
    /// none of the `arguments`: it only may give one as its `result`.
    fn thrown_by(&mut self, callees: &[CalleeOp], arguments: &mut [Argument], result: Var) -> Var {
        if !self.is_text_of_bare(callees, arguments) {
            return self.thrown;
        }
        for argument in arguments {
            self.push(Op::Flow(argument.value, result));
            argument.value = self.nothing();
        }
        self.var()
    }

    /// Moves to the heap `this`, the object that a function of type `ty` is called on, when the type says what its `this`
    /// is: the object goes to the code of the function.
    fn keep_this(&mut self, this: Option<Var>, ty: Option<TypeId>) {
        let (Some(this), Some(ty)) = (this, ty) else { return };
        let types = &self.model.program.types;
        let declares = |member: &TypeId| match types.get(*member) {
            Type::Object { calls, .. } => calls.iter().any(|call| call.this.is_some_and(|ty| ty != well_known::VOID)),
            _ => false,
        };
        if types.members(ty).iter().any(declares) {
            self.push(Op::Raise(this, Level::Core, Reason::UnknownCall, true));
        }
    }

    /// Moves to the heap the argument that a type guard makes a value of its type of: the new one holds what is inside.
    fn keep_guarded(&mut self, callee: &Expr, this: Option<Var>, arguments: &[Argument]) {
        self.keep_for_guards(this, arguments);
        let types = &self.model.program.types;
        let Some((at, told)) = guarded_argument(self.model, self.file, callee) else { return };
        let is_open = |ty: &TypeId| matches!(types.get(*ty), Type::Unknown | Type::Param(_));
        let Some(argument) = arguments.get(at) else { return };
        let takes_any = argument.ty.is_none_or(|ty| types.members(ty).iter().any(is_open));
        if takes_any && !types.members(told).iter().all(|ty| is_primitive(types, *ty)) {
            self.push(Op::Raise(argument.value, Level::Core, Reason::Native, true));
        }
    }

    /// The same for a call given a type guard, as `values.filter(isUser)`: what it calls may make one of any value of
    /// the receiver or of the other arguments.
    fn keep_for_guards(&mut self, this: Option<Var>, arguments: &[Argument]) {
        let is_guard = |argument: &&Argument| argument.ty.is_some_and(|ty| self.makes_values(ty));
        let (guards, others): (Vec<&Argument>, Vec<&Argument>) = arguments.iter().partition(is_guard);
        if guards.is_empty() {
            return;
        }
        for value in this.into_iter().chain(others.into_iter().map(|argument| argument.value)) {
            self.push(Op::Raise(value, Level::Core, Reason::Native, true));
        }
    }

    /// Whether a function of type `ty` is a type guard that takes a value of no known type for an object of one.
    fn makes_values(&self, ty: TypeId) -> bool {
        let types = &self.model.program.types;
        let Some((Predicate { ty: Some(told), .. }, Some(from))) = guard_of(types, ty) else { return false };
        let is_open = |ty: &TypeId| matches!(types.get(*ty), Type::Unknown | Type::Param(_));
        types.members(from).iter().any(is_open) && !types.members(told).iter().all(|ty| is_primitive(types, *ty))
    }

    /// The arguments of the function of a tagged template.
    fn tagged_arguments(&mut self, tagged: &'p TaggedTpl) -> Vec<Argument> {
        // The strings come first: a frozen array made once.
        let mut arguments = vec![Argument { value: self.global, spread: false, ty: None }];
        for expr in &tagged.tpl.exprs {
            arguments.extend(self.argument(expr, false));
        }
        arguments
    }

    /// The value of the function that `callee` names, when it captures something.
    fn named_environment(&mut self, callee: &'p Expr) -> Option<Var> {
        match self.model.named(self.file, callee) {
            Some(Named::Function(id)) if self.facts.has_environment(id) => self.expr(callee),
            _ => None,
        }
    }

    /// Whether the code of the call may make the text, in place of the function.
    fn makes_text(&self, callees: &[CalleeOp]) -> bool {
        let [CalleeOp::Functions(ids)] = callees else { return false };
        ids.iter().any(|id| {
            let info = &self.model.functions[*id];
            templates::makes_text(self.model.program, info.node.file, &info.name)
        })
    }

    /// The calls of what the one at `node` runs when its receiver `this`, their first argument, is a value of the
    /// library; the nodes of their results.
    fn calls_of_kinds(&mut self, this: Var, arguments: &[Argument], node: Node) -> Vec<Var> {
        let kinds = self.model.program.kinds_at(self.file, node.span());
        let functions: Vec<FunctionId> =
            kinds.iter().filter_map(|kind| kind.symbol.and_then(|symbol| self.model.function_of(symbol))).collect();
        let mut results = Vec::new();
        if let Some(push) = kinds.iter().find(|kind| kind.symbol.is_none()).and_then(|_| natives::method(PUSH)) {
            let (result, thrown) = (self.var(), self.thrown);
            let callees = vec![CalleeOp::Native(push)];
            let (this, arguments, join) = (Some(this), arguments.to_vec(), Join::Floating);
            self.push(Op::Call(CallOp {
                callees,
                this,
                arguments,
                rest: None,
                named: None,
                result,
                thrown,
                join,
                member: Member::Value,
            }));
        }
        for function in functions {
            let receiver = Argument { value: this, spread: false, ty: None };
            let arguments = [receiver].into_iter().chain(arguments.iter().copied()).collect();
            let rest = rest_position(self.model, function);
            let arguments = self.packed(arguments, rest, node);
            let (callees, result, thrown) = (vec![CalleeOp::Functions(vec![function])], self.var(), self.thrown);
            let join = Join::Floating;
            self.push(Op::Call(CallOp {
                callees,
                this: None,
                arguments,
                rest,
                named: None,
                result,
                thrown,
                join,
                member: Member::Value,
            }));
            results.push(result);
        }
        results
    }

    /// Whether the call of `callee` goes straight to native code, which takes its arguments one by one. A call of a
    /// method of an interface goes by the type of the method, also when a value of the library has the method.
    fn is_native_call(&self, callees: &[CalleeOp], callee: &Expr) -> bool {
        let of_interface = match peel(callee) {
            Expr::Member(member) if !self.is_library_name(&member.obj) => {
                !is_core_value(self.model, self.type_of(&member.obj))
            }
            _ => false,
        };
        !of_interface && callees.iter().all(|callee| matches!(callee, CalleeOp::Native(_)))
    }

    /// The position of the rest parameter of what a call calls, whose type is `ty`: the caller goes by the type, which
    /// can ask for other parameters than the function has.
    fn rest(&self, callees: &[CalleeOp], ty: Option<TypeId>) -> Option<usize> {
        let types = &self.model.program.types;
        let calls = |member: TypeId| {
            let shape = match types.get(member) {
                Type::Instance { generic, .. } => types.generic_body(*generic),
                _ => member,
            };
            let Type::Object { calls, .. } = types.get(shape) else { return None };
            (!calls.is_empty()).then_some(calls)
        };
        if let Some(calls) = ty.and_then(|ty| types.members(ty).into_iter().find_map(calls)) {
            return calls.iter().find_map(|call| call.params.iter().position(|param| param.rest));
        }
        callees.iter().find_map(|callee| match callee {
            CalleeOp::Functions(ids) => ids.iter().find_map(|id| rest_position(self.model, *id)),
            _ => None,
        })
    }

    /// The position of the rest parameter of the constructor that a `new` at `node` calls through the value `callee`.
    fn rest_of_constructor(&self, callee: &Expr, node: Node) -> Option<usize> {
        let program = self.model.program;
        if let Some(joined) = program.union_signature(self.file, node.span()) {
            return self.rest(&[], Some(joined));
        }
        let of_member = |member: TypeId| {
            if let Some(class) = program.classes.iter().find(|class| class.value == member) {
                let mut calls = class.overloads.iter().chain([&class.construct]);
                return calls.find_map(|call| call.params.iter().position(|param| param.rest));
            }
            let shape = match program.types.get(member) {
                Type::Instance { generic, .. } => program.types.generic_body(*generic),
                _ => member,
            };
            let Type::Object { properties, .. } = program.types.get(shape) else { return None };
            let construct = properties.iter().find(|property| is_construct_key(&property.name))?;
            self.rest(&[], Some(construct.ty))
        };
        program.types.members(self.type_of(callee)?).into_iter().find_map(of_member)
    }

    /// The arguments with those from the position `rest` on in the array the caller makes of them at `node`.
    fn packed(&mut self, mut arguments: Vec<Argument>, rest: Option<usize>, node: Node) -> Vec<Argument> {
        let Some(rest) = rest else { return arguments };
        let array = self.site(node, AllocationKind::Array);
        for (position, argument) in arguments.iter().enumerate() {
            if position >= rest || argument.spread {
                let value = if argument.spread { self.load(argument.value) } else { argument.value };
                self.push(Op::Store { value, object: array });
            }
        }
        arguments.truncate(rest);
        while arguments.len() < rest {
            arguments.push(Argument { value: self.nothing(), spread: false, ty: None });
        }
        arguments.push(Argument { value: array, spread: true, ty: None });
        arguments
    }

    /// The node of a value that is no reference.
    fn nothing(&mut self) -> Var {
        let value = self.var();
        self.push(Op::Bare(value));
        value
    }

    /// The node of a call's result, an allocation when native code makes it, or the code of the call.
    fn result(&mut self, callees: &[CalleeOp], node: Node) -> Var {
        let kind = callees.iter().find_map(|callee| match callee {
            CalleeOp::Native(native) => match native.result {
                Returned::String => Some(AllocationKind::String),
                Returned::Fresh | Returned::Copy | Returned::Made => Some(AllocationKind::Native),
                _ => None,
            },
            _ => None,
        });
        if let Some(kind) = kind {
            return self.site(node, kind);
        }
        let result = self.var();
        if self.makes_text(callees) {
            let text = self.site(node, AllocationKind::String);
            self.push(Op::Flow(text, result));
        }
        result
    }

    fn argument(&mut self, expr: &'p Expr, spread: bool) -> Option<Argument> {
        let ty = self.type_of(expr);
        let value = self.expr(expr)?;
        if !spread || is_core_value(self.model, ty) {
            return Some(Argument { value, spread, ty });
        }
        // The values of an iterator are passed as those of an array.
        let (values, element) = (self.site(self.node(expr), AllocationKind::Array), self.iterated(value, ty));
        self.push(Op::Store { value: element, object: values });
        Some(Argument { value: values, spread, ty: None })
    }

    /// The arguments; one that is not a reference keeps its position.
    fn arguments(&mut self, args: &'p [ExprOrSpread]) -> Vec<Argument> {
        let mut out = Vec::new();
        for arg in args {
            let spread = arg.spread.is_some();
            let (argument, ty) = (self.argument(&arg.expr, spread), self.type_of(&arg.expr));
            out.push(argument.unwrap_or_else(|| Argument { value: self.nothing(), spread, ty }));
        }
        out
    }

    /// What a call of `callee` runs, and its receiver.
    fn callees(&mut self, callee: &'p Expr) -> (Vec<CalleeOp>, Option<Var>) {
        if let Some(member) = callee_member(callee) {
            return self.member_callees(callee, member);
        }
        if let Expr::SuperProp(property) = peel(callee) {
            let found = self.model.super_name(self.file, &property.prop).and_then(|name| {
                self.base()?.1.and_then(|base| self.model.method(base, &name, FunctionKind::Method, false)?.function)
            });
            let callee = found.map_or(CalleeOp::Native(natives::OPAQUE), |f| CalleeOp::Functions(vec![f]));
            return (vec![callee], Some(self.this));
        }
        match self.model.named(self.file, callee) {
            Some(Named::Function(id)) => (vec![CalleeOp::Functions(vec![id])], None),
            Some(Named::Native(name)) => (vec![CalleeOp::Native(self.native_function(&name))], None),
            Some(Named::Binding(symbol)) if self.facts.held.contains_key(&symbol) => {
                (vec![CalleeOp::Functions(self.facts.held[&symbol].clone())], None)
            }
            _ => {
                let value = self.expr(callee).unwrap_or(self.global);
                (vec![CalleeOp::Value(value)], None)
            }
        }
    }

    fn native_function(&self, name: &str) -> Native {
        if self.facts.nocapture.contains(name) {
            return Native { arguments: Arguments::Read, ..natives::OPAQUE };
        }
        natives::function(name)
    }

    fn member_callees(
        &mut self,
        callee: &'p Expr,
        member: &'p rtc_swc::ast::MemberExpr,
    ) -> (Vec<CalleeOp>, Option<Var>) {
        if let MemberProp::Computed(computed) = &member.prop {
            self.expr(&computed.expr);
        }
        let mut names = self.model.member_names(self.file, &member.prop);
        if names.is_empty() {
            names.push(String::new());
        }
        match self.model.named(self.file, callee) {
            Some(Named::Function(id)) => return (vec![CalleeOp::Functions(vec![id])], None),
            Some(Named::Native(name)) => return (vec![CalleeOp::Native(self.native_function(&name))], None),
            _ => {}
        }
        match self.model.named(self.file, &member.obj) {
            Some(Named::Native(object)) if self.is_library_name(&member.obj) => {
                let name = member_name(&member.prop).unwrap_or_default();
                return (vec![CalleeOp::Native(natives::static_member(&object, &name))], None);
            }
            Some(Named::Class(class)) => {
                let method = |name: &String| self.model.method(class, name, FunctionKind::Method, true)?.function;
                let functions: Vec<FunctionId> = names.iter().filter_map(method).collect();
                let mut callees = Vec::new();
                if functions.is_empty() || functions.len() < names.len() {
                    callees.push(CalleeOp::Value(self.global));
                }
                if !functions.is_empty() {
                    callees.push(CalleeOp::Functions(functions));
                }
                return (callees, Some(self.global));
            }
            _ => {}
        }
        let ty = self.type_of(&member.obj);
        let this = self.expr(&member.obj).unwrap_or_else(|| self.var());
        let callees = names.iter().flat_map(|name| self.methods(this, ty, name)).collect();
        (callees, Some(this))
    }

    /// Whether `object` is a name of the standard library, not one a declaration of the program gives.
    fn is_library_name(&self, object: &Expr) -> bool {
        matches!(peel(object), Expr::Ident(ident) if self.model.program.symbol_of(self.file, ident).is_none())
    }

    /// What the call of the member `name` of `this`, of type `ty`, runs: methods, a function the object holds, or
    /// native code.
    fn methods(&mut self, this: Var, ty: Option<TypeId>, name: &str) -> Vec<CalleeOp> {
        let native = natives::method(name).unwrap_or(natives::OPAQUE);
        if is_core_value(self.model, ty) {
            return vec![CalleeOp::Native(native)];
        }
        if let Some(served) = self.facts.served.iter().find(|s| s.caller == self.file && name == FETCH) {
            return vec![CalleeOp::Functions(vec![served.function])];
        }
        let mut out = Vec::new();
        let methods = self.facts.methods(self.model, ty, name, FunctionKind::Method);
        if !methods.is_empty() {
            out.push(CalleeOp::Functions(methods));
        }
        if self.facts.is_stored_in(self.model, ty, name) || self.facts.is_accessor(name) {
            let held = self.read_member(this, ty, &[name.to_owned()]);
            out.push(CalleeOp::Value(held));
        }
        // An object of the library, whose type the checker leaves open or that no class of the program fits. It has none
        // of the members of the program, such as the `pull` of a source of a stream.
        let is_of_library = name.is_empty() || natives::is_library_member(name);
        let open = is_of_library && ty.is_none_or(|ty| crate::compat::may_be_library(&self.model.program.types, ty));
        if out.is_empty() && !self.facts.has_no_receiver(self.model, ty, name) || open {
            out.push(CalleeOp::Native(native));
        }
        out
    }

    /// The class whose member this function is, and its base.
    fn base(&self) -> Option<(ClassId, Option<ClassId>)> {
        let around = std::iter::successors(Some(self.id), |f| self.model.functions[*f].parent);
        let class = around.into_iter().find_map(|f| self.model.functions[f].class)?;
        Some((class, self.model.classes[class].as_ref()?.base))
    }

    /// `super(…)` with `args`.
    fn super_with(&mut self, args: &'p [ExprOrSpread], node: Node) {
        let arguments = self.arguments(args);
        let base = self.base().and_then(|(_, base)| self.model.classes[base?].as_ref());
        let rest = base.and_then(|base| rest_position(self.model, base.constructor));
        let arguments = self.packed(arguments, rest, node);
        self.super_call(arguments);
    }

    fn super_call(&mut self, arguments: Vec<Argument>) {
        let base = self.base().and_then(|(_, base)| self.model.classes[base?].as_ref());
        let rest = base.and_then(|base| rest_position(self.model, base.constructor));
        let callee = match base {
            Some(base) => CalleeOp::Functions(vec![base.constructor]),
            // A class of the library: an error keeps its message and its cause.
            None => CalleeOp::Native(Native { result: Returned::Scalar, arguments: Arguments::Receiver, ..OWN }),
        };
        let (this, result, thrown) = (Some(self.this), self.var(), self.thrown);
        let join = Join::Floating;
        self.push(Op::Call(CallOp {
            callees: vec![callee],
            this,
            arguments,
            rest,
            named: None,
            result,
            thrown,
            join,
            member: Member::Value,
        }));
    }

    /// A derived class without a constructor passes its arguments to its base's, the array of a rest one included.
    pub fn implicit_super(&mut self, _: &'p Class) {
        let count = self.base().map_or(0, |(class, _)| {
            let ancestry = self.model.ancestry(class);
            let constructors = ancestry.iter().filter_map(|c| self.model.classes[*c].as_ref());
            constructors.map(|c| self.model.functions[c.constructor].params.len()).max().unwrap_or_default()
        });
        let rest = rest_position(self.model, self.id);
        let count = rest.map_or(count.max(1), |rest| rest + 1);
        let arguments = (0..count)
            .map(|i| Argument { value: self.label(Label::Param(i)), spread: rest == Some(i), ty: None })
            .collect();
        self.super_call(arguments);
    }

    /// `new callee(…)`.
    fn construct(&mut self, callee: &'p Expr, arguments: Vec<Argument>, node: Node) -> Var {
        let named = self.model.named(self.file, callee);
        let class = if let Some(Named::Class(class)) = named { Some(class) } else { None };
        let rest = if named.is_none() { self.rest_of_constructor(callee, node) } else { None };
        let (callee, kind) = match named {
            Some(Named::Class(class)) => match &self.model.classes[class] {
                Some(info) => (CalleeOp::Functions(vec![info.constructor]), AllocationKind::Instance),
                None => (CalleeOp::Native(natives::OPAQUE), AllocationKind::Native),
            },
            Some(Named::Native(name)) => (CalleeOp::Native(natives::constructor(&name)), AllocationKind::Native),
            _ => {
                self.expr(callee);
                (CalleeOp::Native(natives::OPAQUE), AllocationKind::Native)
            }
        };
        let rest = self.rest(std::slice::from_ref(&callee), None).or(rest);
        let arguments = self.packed(arguments, rest, node);
        let made = self.site(node, kind);
        let is_native = matches!(callee, CalleeOp::Native(_));
        let result = if is_native { made } else { self.var() };
        let (this, thrown) = ((!is_native).then_some(made), self.thrown);
        let join = Join::Floating;
        self.push(Op::Call(CallOp {
            callees: vec![callee],
            this,
            arguments,
            rest,
            named: None,
            result,
            thrown,
            join,
            member: Member::Value,
        }));
        if class.is_some_and(|class| self.model.has_then(class)) {
            // A microtask may call its `then`.
            self.push(Op::Raise(made, Level::Core, Reason::Native, true));
        }
        made
    }

    /// The value of the member `name` of `object`, which may be an accessor.
    pub fn read_member(&mut self, object: Var, ty: Option<TypeId>, names: &[String]) -> Var {
        let into = self.var();
        if self.may_hold(names) {
            self.push(Op::Load { object, into });
        }
        for name in names.iter().filter(|n| self.facts.is_accessor(n)) {
            self.access(object, ty, name, FunctionKind::Getter, Vec::new(), into);
        }
        for method in names.iter().flat_map(|n| self.facts.methods(self.model, ty, n, FunctionKind::Method)) {
            self.push(Op::Function(into, method));
        }
        into
    }

    /// The own values of `object`, as a copy reads them: those it holds, and what its getters give.
    pub fn own_values(&mut self, object: Var) -> Var {
        let into = self.load(object);
        if self.facts.has_held_accessors() {
            let (this, thrown, join) = (Some(object), self.thrown, Join::Floating);
            let callees = vec![CalleeOp::Value(into)];
            self.push(Op::Call(CallOp {
                callees,
                this,
                arguments: Vec::new(),
                rest: None,
                named: None,
                result: into,
                thrown,
                join,
                member: Member::Getter,
            }));
        }
        into
    }

    /// `object.name = value`.
    pub fn store_member(&mut self, object: Var, ty: Option<TypeId>, names: &[String], value: Option<Var>) {
        if self.may_hold(names) {
            self.push_store(value, object);
        }
        for name in names.iter().filter(|n| self.facts.is_accessor(n)) {
            let value = value.unwrap_or_else(|| self.var());
            let (arguments, result) = (vec![Argument { value, spread: false, ty: None }], self.var());
            self.access(object, ty, name, FunctionKind::Setter, arguments, result);
        }
    }

    /// Whether an object may hold a value under one of `names`, or under any name when there is none: an accessor no
    /// object holds a value under is only the calls of its functions.
    fn may_hold(&self, names: &[String]) -> bool {
        names.is_empty() || names.iter().any(|n| !self.facts.is_accessor(n) || self.facts.is_stored(n))
    }

    /// The call of the accessors `name` may be on `object`.
    fn access(
        &mut self,
        object: Var,
        ty: Option<TypeId>,
        name: &str,
        kind: FunctionKind,
        arguments: Vec<Argument>,
        result: Var,
    ) {
        let mut callees = vec![CalleeOp::Functions(self.facts.methods(self.model, ty, name, kind))];
        if self.facts.is_held_accessor_in(self.model, ty, name) {
            let held = self.load(object);
            callees.push(CalleeOp::Value(held));
        }
        let (this, thrown) = (Some(object), self.thrown);
        let join = Join::Floating;
        let member = if kind == FunctionKind::Getter { Member::Getter } else { Member::Setter };
        self.push(Op::Call(CallOp { callees, this, named: None, arguments, rest: None, result, thrown, join, member }));
    }

    /// Calls the methods of the program that `name`, a member the language calls by itself, is on `this`; `join` says how
    /// it waits for what they give.
    fn implicit(&mut self, this: Var, ty: Option<TypeId>, name: &str, join: Join) -> Option<Var> {
        let mut methods = self.facts.methods(self.model, ty, name, FunctionKind::Method);
        methods.retain(|id| join != Join::Never || !self.facts.gives_promise(*id));
        let mut callees = vec![CalleeOp::Functions(methods.clone())];
        if self.facts.is_stored_in(self.model, ty, name) {
            let held = self.load(this);
            callees.push(CalleeOp::Value(held));
        } else if methods.is_empty() {
            return None;
        }
        Some(self.run_on(this, callees, Member::Value, join))
    }

    /// Calls what `member` says of `callees` on `this` without arguments; the node of the result.
    fn run_on(&mut self, this: Var, callees: Vec<CalleeOp>, member: Member, join: Join) -> Var {
        let (thrown, result) = (self.thrown, self.var());
        self.push(Op::Call(CallOp {
            callees,
            this: Some(this),
            arguments: Vec::new(),
            rest: None,
            named: None,
            result,
            thrown,
            join,
            member,
        }));
        result
    }

    /// What `callee` calls of its `arguments` when it is a function of the library; gives the text of `textOf`.
    fn implied(&mut self, callee: &Expr, arguments: &[Argument]) -> Option<Var> {
        let Some(Named::Native(name)) = self.model.named(self.file, callee) else { return None };
        let text = arguments.first().and_then(|first| self.implied_by(&name, first.value, first.ty));
        self.reads_keys(&arguments[..natives::keys_of(&name).min(arguments.len())]);
        text
    }

    /// What the function `name` of the library calls of its first argument `value`; gives the text of `textOf`.
    fn implied_by(&mut self, name: &str, value: Var, ty: Option<TypeId>) -> Option<Var> {
        match name {
            "textOf" => return Some(self.convert(value, ty)),
            "toNumber" => {
                self.convert(value, ty);
            }
            "localTextOf" => {
                let given = self.implicit(value, ty, "toLocaleString", Join::Never);
                let text = self.convert(value, ty);
                if let Some(given) = given {
                    self.push(Op::Flow(given, text));
                }
                return Some(text);
            }
            // Any object inside may have a `toJSON` or a getter, which may keep it. What they give is only read.
            "toJsonText" => {
                let inside = self.load(value);
                for object in [value, inside] {
                    self.implicit(object, None, TO_JSON, Join::Awaited);
                }
                if self.facts.has_held_accessors() {
                    self.run_on(inside, vec![CalleeOp::Value(inside)], Member::Getter, Join::Awaited);
                }
            }
            "toJsonValue" => {
                if let Some(given) = self.implicit(value, None, TO_JSON, Join::Awaited) {
                    self.push(Op::Raise(given, Level::Core, Reason::Native, true));
                }
            }
            "propertyOf" => {
                let getters = self.facts.getters(self.model);
                let (thrown, result) = (self.thrown, self.var());
                self.push(Op::Call(CallOp {
                    callees: vec![CalleeOp::Functions(getters)],
                    this: Some(value),
                    arguments: Vec::new(),
                    rest: None,
                    named: None,
                    result,
                    thrown,
                    join: Join::Awaited,
                    member: Member::Getter,
                }));
                self.push(Op::Raise(result, Level::Core, Reason::Native, true));
            }
            _ => {}
        }
        None
    }

    /// Runs the getters that `keys`, and the objects inside, may have: what a key is made of is read of it. A key that
    /// holds its getters lives as long as the core, where any code may call them.
    fn reads_keys(&mut self, keys: &[Argument]) {
        for key in keys {
            let inside = self.load(key.value);
            for object in [key.value, inside] {
                let getters = self.facts.getters(self.model);
                self.run_on(object, vec![CalleeOp::Functions(getters)], Member::Getter, Join::Awaited);
            }
        }
    }

    /// `value` turned into a text or a number: itself when it is a string, or what its method gives.
    pub fn convert(&mut self, value: Var, ty: Option<TypeId>) -> Var {
        let text = self.var();
        if may_be_text(self.model, ty) {
            self.push(Op::Flow(value, text));
        }
        if !is_core_value(self.model, ty) {
            for name in ["toString", "valueOf", "[Symbol.toPrimitive]"] {
                if let Some(given) = self.implicit(value, ty, name, Join::Never) {
                    self.push(Op::Flow(given, text));
                }
            }
            let tags = self.facts.methods(self.model, ty, TO_STRING_TAG, FunctionKind::Getter);
            if !tags.is_empty() {
                self.run_on(value, vec![CalleeOp::Functions(tags)], Member::Getter, Join::Never);
            }
        }
        text
    }

    /// An element of `source`, which a `for…of`, a spread, an array pattern or a `yield*` goes over.
    pub fn iterated(&mut self, source: Var, ty: Option<TypeId>) -> Var {
        let element = self.load(source);
        if is_core_value(self.model, ty) {
            return element;
        }
        // A collection of `std` gives its values without an iterator.
        for name in ["first$", "after$"] {
            self.implicit(source, ty, name, Join::Never);
        }
        if let Some(value) = self.implicit(source, ty, "value$", Join::Never) {
            self.push(Op::Flow(value, element));
        }
        // Only `for await` and `yield*` ask for an asynchronous iterator, and they come as a function that gives the steps.
        let name = "[Symbol.iterator]";
        let Some(iterator) = self.implicit(source, ty, name, Join::Never) else { return element };
        self.push(Op::Load { object: iterator, into: element });
        let given = ty.and_then(|ty| given_by(&self.model.program.types, ty, name));
        for ty in given.map_or(vec![None], |types| types.into_iter().map(Some).collect()) {
            if let Some(step) = self.implicit(iterator, ty, "next", Join::Never) {
                self.push(Op::Load { object: step, into: element });
            }
            // What stops before the end closes the iterator.
            self.implicit(iterator, ty, "return", Join::Never);
        }
        element
    }

    /// The end of the scope of a `using`.
    pub fn dispose(&mut self, value: Option<Var>) {
        if let Some(value) = value {
            for name in ["[Symbol.dispose]", "[Symbol.asyncDispose]"] {
                self.implicit(value, None, name, Join::Awaited);
            }
        }
    }

    /// The call of the component a JSX element names, with its attributes.
    pub fn component(&mut self, name: &'p JSXElementName, made: Var) {
        let JSXElementName::Ident(ident) = name else { return };
        // A name in lower case is an element of HTML.
        if ident.sym.chars().next().is_none_or(char::is_lowercase) {
            return;
        }
        let callee = match self.model.named_ident(self.file, ident) {
            Named::Function(id) => CalleeOp::Functions(vec![id]),
            Named::Binding(symbol) => CalleeOp::Value(self.symbol(symbol)),
            _ => CalleeOp::Native(natives::OPAQUE),
        };
        let (thrown, result) = (self.thrown, self.var());
        let arguments = vec![Argument { value: made, spread: false, ty: None }];
        let join = Join::Floating;
        self.push(Op::Call(CallOp {
            callees: vec![callee],
            this: None,
            arguments,
            rest: None,
            named: None,
            result,
            thrown,
            join,
            member: Member::Value,
        }));
        self.push(Op::Store { value: result, object: made });
    }
}

/// The position of the rest parameter of the function `id`; the constructor a class does not write has that of its
/// superclass.
pub fn rest_position(model: &Model<'_>, id: FunctionId) -> Option<usize> {
    let own = |id: FunctionId| {
        let is_rest = |param: &Param<'_>| matches!(param, Param::Pattern(rtc_swc::ast::Pat::Rest(_)));
        model.functions[id].params.iter().position(is_rest)
    };
    let Body::Class(_) = model.functions[id].body else { return own(id) };
    let ancestry = model.functions[id].class.map(|class| model.ancestry(class)).unwrap_or_default();
    let mut constructors = ancestry.iter().filter_map(|class| Some(model.classes[*class].as_ref()?.constructor));
    let is_written = |id: &FunctionId| match model.functions[*id].body {
        Body::Class(class) => {
            class.body.iter().any(|m| matches!(m, rtc_swc::ast::ClassMember::Constructor(c) if c.body.is_some()))
        }
        _ => false,
    };
    constructors.find(is_written).and_then(own)
}

/// A native function of the class a class of the program extends.
const OWN: Native = Native { arguments: Arguments::Receiver, result: Returned::Scalar, pure: true, ..natives::OPAQUE };
