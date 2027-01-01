//! Functions: their parameters, with defaults, and their result.

use rtc_analysis::called::{function_arguments, held_arguments};
use rtc_analysis::escape::Region;
use rtc_analysis::escape::ops::AllocationKind;
use rtc_analysis::model::Node;
use rtc_analysis::mono::extended;
use rtc_analysis::shapes::rest_type;
use rtc_analysis::subst::Env;
use rtc_ir::{Op, Signature, Type, Value};
use rtc_swc::ast::{ArrowExpr, ArrowFunctionBody, Expr, Pat, RestPat, Stmt};
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::{Signature as CheckedSignature, Type as Checked, TypeId};
use rtc_types::ir::SymbolId;

use crate::captures::names;
use crate::context::{FunctionCx, Lower, ModuleCx, Receiver, Scope};
use crate::coverage::Kind;
use crate::destructure::Mode;
use crate::exceptions::Exit;
use crate::instances::for_requests;
use crate::overloads::{Entry, implementation_name};
use crate::places::Place;
use crate::receivers::has_receiver;
use crate::ssa::index;

/// The body of a function in the source.
#[derive(Clone, Copy)]
pub(crate) enum Code<'s> {
    Statements(&'s [Stmt]),
    Expression(&'s Expr),
}

/// A function in the source: a declaration, an expression or an arrow.
pub(crate) struct Source<'s> {
    pub span: Span,
    pub params: Vec<&'s Pat>,
    pub code: Code<'s>,
    pub is_async: bool,
    pub is_generator: bool,
}

/// The environment of a closure: its type, and where each captured variable and `this` are in it.
pub(crate) struct Environment {
    pub ty: Type,
    /// The type its code sees it as, when it is another.
    pub seen: Option<Type>,
    pub places: Vec<(SymbolId, Place)>,
    pub this: Option<u32>,
    /// The class whose code the closure is written in.
    pub scope: Option<Scope>,
}

impl<'s> Source<'s> {
    /// A function declared or written as an expression; none without a body, as in an overload.
    pub fn function(function: &'s rtc_swc::ast::Function) -> Option<Self> {
        Some(Self {
            span: function.span,
            params: function.params.iter().map(|p| &p.pat).collect(),
            code: Code::Statements(&function.body.as_ref()?.stmts),
            is_async: function.is_async,
            is_generator: function.is_generator,
        })
    }

    pub fn arrow(arrow: &'s ArrowExpr) -> Self {
        let code = match &*arrow.body {
            ArrowFunctionBody::FunctionBody(body) => Code::Statements(&body.stmts),
            ArrowFunctionBody::Expr(expr) => Code::Expression(expr),
        };
        let params = arrow.params.iter().collect();
        Self { span: arrow.span, params, code, is_async: arrow.is_async, is_generator: false }
    }
}

/// Lowers a function into its module, before the functions written inside it.
pub(crate) fn lower(
    cx: &mut ModuleCx<'_>,
    name: String,
    source: &Source<'_>,
    ty: TypeId,
    env: Option<Environment>,
) -> Lower<()> {
    let signature = cx.signature_of(ty, source.span)?;
    if let Some(own) = cx.implemented_at(source.span) {
        let (call, own_call) = (cx.call_of(ty), cx.call_of(own));
        let (Some(call), Some(own_call)) = (call, own_call) else { return cx.fail(source.span, "these overloads") };
        if has_receiver(&call) != has_receiver(&own_call) {
            return cx.fail(source.span, "overloads that do not all declare `this`");
        }
        let kept = env.as_ref().map(|env| env.ty.clone());
        let whole = cx.signature_of(own, source.span)?;
        let types = cx.parameter_types(own);
        let code = implementation_name(&name);
        emit(cx, code, source.span, &whole, env, |function, params| {
            function.own_code(source, params, &types, whole.receiver)
        })?;
        return cx.entry(Entry { name, signature, before: 0, env: kept, call: &call, own: &own_call }, source.span);
    }
    let types = cx.parameter_types(ty);
    emit(cx, name, source.span, &signature, env, |function, params| {
        function.own_code(source, params, &types, signature.receiver)
    })
}

/// Adds to the module the function `name`, whose code `lower` gives from the values of its parameters.
pub(crate) fn emit(
    cx: &mut ModuleCx<'_>,
    name: String,
    span: Span,
    signature: &Signature,
    env: Option<Environment>,
    lower: impl FnOnce(&mut FunctionCx<'_, '_>, &[Value]) -> Lower<()>,
) -> Lower<()> {
    let position = cx.out.functions.len();
    let mut function = FunctionCx::new(cx, name, signature.ret.clone(), span);
    let seen = env.as_ref().and_then(|env| env.seen.clone());
    if let Some(env) = env {
        let kept = function.body.param(env.ty);
        function.env = Some(kept);
        function.places.extend(env.places);
        function.this = env.this.map(Receiver::Captured);
        function.scope = env.scope;
    }
    let params: Vec<Value> = signature.params.iter().map(|ty| function.body.param(ty.clone())).collect();
    if let (Some(kept), Some(seen)) = (function.env, seen) {
        function.env = Some(function.cast(kept, &seen));
    }
    let lowered = match lower(&mut function, &params) {
        Ok(()) => function.finish(span),
        Err(error) => Err(error),
    };
    match lowered {
        Ok(done) => cx.out.functions.insert(position, done),
        Err(error) => {
            // The functions written inside it go with it.
            cx.out.functions.drain(position..);
            let functions = &cx.out.functions;
            cx.adapters.retain(|_, name| functions.iter().any(|f| f.name == *name));
            return Err(error);
        }
    }
    Ok(())
}

impl ModuleCx<'_> {
    /// Whether the rest parameter of the function at `span` lives as long as the core.
    pub fn keeps_rest(&self, span: Span) -> bool {
        self.shared.analysis.escape.kept_rests.contains(&Node::new(self.file, span))
    }

    /// The tuple that the rest parameter `rest` is, which a call passes element by element; none for an array.
    fn tuple_of_rest(&self, rest: &RestPat) -> Option<TypeId> {
        let ty = self.concrete(rest_type(self.shared.model, self.file, rest)?);
        matches!(self.structure(ty), Checked::Tuple { .. }).then_some(ty)
    }
}

impl FunctionCx<'_, '_> {
    /// The code of a function that is no method of a class: its first parameter is `this` when `receiver` says so.
    fn own_code(&mut self, source: &Source<'_>, params: &[Value], types: &[TypeId], receiver: bool) -> Lower<()> {
        if let (Some(this), Some(ty)) = (params.first().filter(|_| receiver), types.first()) {
            self.take_receiver(*this, *ty, source.span)?;
        }
        self.code(source, &params[usize::from(receiver)..], &types[usize::from(receiver)..])
    }

    pub fn code(&mut self, source: &Source<'_>, params: &[Value], types: &[TypeId]) -> Lower<()> {
        if source.is_generator {
            return self.generator(source, params, types);
        }
        let mut keeps_rest = self.cx.keeps_rest(source.span);
        if source.is_async {
            let promise = self.promise_among(&self.ret);
            let (is_tuple, has_list) = self.rest_passed(&source.params);
            let keeps_list = keeps_rest && has_list;
            keeps_rest &= is_tuple;
            if keeps_list || promise.is_some() {
                self.called_through(source.span, keeps_list, promise)?;
            }
            self.begin_async(source.span)?;
        }
        self.parameters((&source.params, keeps_rest), params, types)?;
        self.covered(Kind::Function, source.span);
        match source.code {
            Code::Statements(stmts) => {
                self.block(stmts)?;
                self.end_of_code(source.span)
            }
            Code::Expression(expr) => {
                let value = self.expr(expr)?;
                self.return_value(value, expr.span())
            }
        }
    }

    /// Binds the parameters `pats` to the values a call gives, of the checker's types `types`.
    /// `keeps_rest` says that the array of a rest parameter goes to the heap.
    pub fn parameters(&mut self, (pats, keeps_rest): (&[&Pat], bool), values: &[Value], types: &[TypeId]) -> Lower<()> {
        for (place, pat) in pats.iter().enumerate() {
            if let Pat::Rest(rest) = pat
                && let Some(tuple) = self.cx.tuple_of_rest(rest)
            {
                let ty = self.cx.value_type(tuple, rest.span)?;
                if let Type::Array(element) = &ty {
                    let list = self.listed_rest(rest, (&values[place..], keeps_rest), (tuple, element))?;
                    return self.parameter(pat, list, tuple);
                }
                let region =
                    if keeps_rest { Region::Heap } else { self.cx.region_of(AllocationKind::Array, rest.span)? };
                let object = self.alloc(ty, region);
                for (field, value) in values[place..].iter().enumerate() {
                    self.store_field(object, index(field), *value);
                }
                return self.parameter(pat, object, tuple);
            }
            if let (Some(value), Some(ty)) = (values.get(place), types.get(place)) {
                let value = if keeps_rest && matches!(pat, Pat::Rest(_)) { self.kept_rest(*value) } else { *value };
                self.parameter(pat, value, *ty)?;
            }
        }
        Ok(())
    }

    /// Whether the rest parameter among `pats` is a tuple, which a call passes element by element, and whether the last
    /// argument is an array of it.
    fn rest_passed(&self, pats: &[&Pat]) -> (bool, bool) {
        let Some(Pat::Rest(rest)) = pats.last() else { return (false, false) };
        match self.cx.tuple_of_rest(rest).map(|tuple| self.cx.structure(tuple)) {
            Some(Checked::Tuple { shape, .. }) => (true, shape.rest),
            _ => (false, true),
        }
    }

    /// The array of `element` of the rest parameter `rest`, of the type `tuple`, which has any number of elements:
    /// `values` are the arguments of its places, and the array of those after them if it takes any number.
    fn listed_rest(
        &mut self,
        rest: &RestPat,
        (values, keeps_rest): (&[Value], bool),
        (tuple, element): (TypeId, &Type),
    ) -> Lower<Value> {
        let Checked::Tuple { elements, shape, .. } = self.cx.structure(tuple) else {
            return self.fail(rest.span, "this type of a rest parameter");
        };
        let (first, list) = values.split_at(values.len() - usize::from(shape.rest));
        let region = if keeps_rest { Region::Heap } else { self.cx.region_of(AllocationKind::Array, rest.span)? };
        let none = self.int(Type::I64, 0);
        let into = self.new_array(element, none, region);
        self.gather(into, (first, list), (0, shape.required(elements.len())), rest.span)
    }

    /// The promise among the members of `ret`, which is none itself: `Promise<A> | A` lets a function be `async` or
    /// not.
    fn promise_among(&self, ret: &Type) -> Option<Type> {
        if matches!(ret, Type::Promise(_)) {
            return None;
        }
        self.cx.members(ret).into_iter().find(|member| matches!(member, Type::Promise(_)))
    }

    /// Makes this `async` function the code of the one that the program calls, which it adds with its name. With
    /// `keeps_rest` the array of the rest parameter, the last one, goes to the heap before the call, since the state
    /// takes the arguments before the code begins. With `promise` this function gives it, and the other one gives it as
    /// one of the values that the program may get.
    fn called_through(&mut self, span: Span, keeps_rest: bool, promise: Option<Type>) -> Lower<()> {
        let body = format!("{}.@body", self.name);
        let name = std::mem::replace(&mut self.name, body.clone());
        let signature = Signature::new(self.body.param_types(), self.ret.clone());
        if let Some(promise) = promise {
            self.ret = promise;
        }
        let made = self.ret.clone();
        emit(self.cx, name, span, &signature, None, |f, params| {
            let mut args = params.to_vec();
            if let Some(list) = args.last_mut().filter(|_| keeps_rest) {
                *list = f.kept_rest(*list);
            }
            let value = f.call_op(Op::Call { function: body, args }, made);
            let value = f.convert(value, &signature.ret, span)?;
            f.body.end(Op::Return(Some(value)));
            Ok(())
        })
    }

    /// `list`, the array of a rest parameter that lives as long as the core, in the heap.
    fn kept_rest(&mut self, list: Value) -> Value {
        let ty = self.ty(list);
        let object = self.cast(list, &Type::Ptr);
        let kept = self.call_runtime("rt_array_kept", vec![object]);
        self.cast(kept, &ty)
    }

    /// The end of the code of a function, which returns `undefined`.
    pub fn end_of_code(&mut self, span: Span) -> Lower<()> {
        let ret = self.ret.clone();
        if ret == Type::Void || self.cx.members(&ret).contains(&Type::Undefined) {
            return self.return_nothing(span);
        }
        // The checker saw that no path gets here, unless what a `switch` asks about is none of the values of its type.
        self.is_none_of(&ret);
        Ok(())
    }

    /// Returns `undefined`.
    pub fn return_nothing(&mut self, span: Span) -> Lower<()> {
        let value = self.undefined();
        self.return_plain(value, span)
    }

    /// Returns `value`.
    pub fn return_value(&mut self, value: Value, span: Span) -> Lower<()> {
        if let Some(turns) = &self.turns {
            let given = if self.ret == Type::Void { Type::Undefined } else { self.ret.clone() };
            let value = if turns.is_async() { self.wait_for(value, &given, span)? } else { value };
            return self.return_plain(value, span);
        }
        if self.suspends.is_some() && self.cx.may_be_promise(self.body.type_of(value)) {
            return self.return_promise(value, span);
        }
        self.return_plain(value, span)
    }

    /// Returns `value`, which is no promise when the function is `async`.
    pub fn return_plain(&mut self, value: Value, span: Span) -> Lower<()> {
        let ret = self.ret.clone();
        if ret == Type::Void {
            return self.leave_by(Exit::Return, None);
        }
        match self.plain_as(value, &ret, span)? {
            Some(value) => self.leave_by(Exit::Return, Some(value)),
            None => Ok(()),
        }
    }

    /// Gives a parameter its argument.
    pub fn parameter(&mut self, pat: &Pat, value: Value, ty: TypeId) -> Lower<()> {
        names(pat).into_iter().try_for_each(|ident| self.open(ident).map(|_| ()))?;
        self.bind(pat, value, &[ty], Mode::Declare)
    }

    /// The name and the checker's type of a function declared at the top level of a module, with the type arguments
    /// `given`, through the signature `called` when it is for a call.
    pub fn function_named(
        &mut self,
        symbol: SymbolId,
        through: (&[TypeId], Option<&CheckedSignature>),
        span: Span,
    ) -> Lower<(String, TypeId)> {
        self.version_named(symbol, through, span, None)
    }

    /// The same for the call at `call` of the function by its name, which runs the version that the analysis says.
    pub fn function_called(
        &mut self,
        symbol: SymbolId,
        through: (&[TypeId], Option<&CheckedSignature>),
        span: Span,
        call: Span,
    ) -> Lower<(String, TypeId)> {
        self.version_named(symbol, through, span, Some(call))
    }

    fn version_named(
        &mut self,
        symbol: SymbolId,
        (given, called): (&[TypeId], Option<&CheckedSignature>),
        span: Span,
        call: Option<Span>,
    ) -> Lower<(String, TypeId)> {
        let shared = self.cx.shared;
        let info = &self.cx.program().symbols[symbol];
        let function = shared.functions.get(&symbol).copied();
        let names = function.map_or(&[][..], |id| shared.model.functions[id].type_params.as_slice());
        let arguments = |id| {
            let types = &mut *shared.types.borrow_mut();
            if given.is_empty()
                && called.is_none()
                && let Some(held) = held_arguments(shared.model, types, symbol, &Env::new())
            {
                return held;
            }
            function_arguments(shared.model, types, (id, &Env::new()), (given, called))
        };
        let given = function.map(arguments);
        let env = extended(Env::new(), names, &given.unwrap_or_default());
        let Some(name) = function.and_then(|id| shared.instances.name_of(id, &env)) else {
            return self.fail(span, "a function the analysis did not find");
        };
        let ty = self.cx.instantiated(info.ty, &env, function);
        let is_for_requests = function.zip(call).is_some_and(|(id, call)| self.cx.is_for_requests(id, call));
        let name = if is_for_requests { for_requests(name) } else { name.to_owned() };
        if info.file != self.cx.file {
            let signature = self.cx.signature_of(ty, span)?;
            self.cx.declare(&name, signature);
        }
        Ok((name, ty))
    }
}
