//! Purity, for `comptime` and static pages: which functions change nothing outside their
//! arguments and their result, and which of those give a result that depends only on their arguments and on
//! constants.

use std::collections::{BTreeMap, BTreeSet};

use rtc_swc::ast::{
    AssignExpr, AssignOp, AssignTarget, AssignTargetPat, BinaryOp, ClassMember, Decl, Expr, ForHead, JSXElement,
    JSXElementName, Pat, PropOrSpread, SimpleAssignTarget, Stmt, UnaryOp, VarDeclOrExpr, VarDeclarator,
};
use rtc_types::intern::{Type, TypeId};
use rtc_types::ir::SymbolId;
use rtc_types::walk::{Visit, walk_expr, walk_jsx, walk_pat, walk_stmt};

use crate::devirt::{Target, Targets};
use crate::escape::facts::is_core_value;
use crate::model::{Body, FunctionId, FunctionKind, Model, Named, Param, callee_member, member_name, peel};
use crate::natives::{self, Native, Returned};
use crate::parallel::{Here, Workers, in_parallel};
use crate::reach::Reach;
use crate::uses::NameUse;

/// What a function may do besides computing its result.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Purity {
    /// Nothing, and its result depends only on its arguments and on constants.
    Pure,
    /// Nothing, but it reads what may change: a module binding, the clock.
    ReadsOnly,
    /// It changes something outside its arguments, or runs code nothing is known of.
    Impure,
}

impl Given {
    fn unknown() -> Self {
        Self { has_unknown: true, ..Self::default() }
    }
}

/// The purity of every function that runs.
pub type Purities = BTreeMap<FunctionId, Purity>;

/// What one function does by itself.
#[derive(Clone, Debug, Default)]
struct Effects {
    purity: Option<Purity>,
    /// It writes to an object it is given.
    writes_arguments: bool,
    /// The variables of functions around it that it assigns.
    writes: BTreeSet<SymbolId>,
    /// It calls a function it is given.
    calls_arguments: bool,
    /// What it calls.
    calls: Vec<Call>,
}

/// A call of a function of the program.
#[derive(Clone, Debug)]
struct Call {
    function: FunctionId,
    /// Whether an object of a module is among what it gives.
    gives_outside: bool,
    /// The functions it gives.
    given: Given,
}

/// The functions given to another one, which may call them.
#[derive(Clone, Debug, Default)]
struct Given {
    functions: Vec<FunctionId>,
    /// One of them came as an argument.
    forwards: bool,
    /// Nothing is known of one of them.
    has_unknown: bool,
}

/// The purity of the functions `reach` found.
#[must_use]
pub fn purity(model: &Model<'_>, reach: &Reach, targets: &Targets) -> Purities {
    purity_and_writers(model, reach, targets, &Here).0
}

/// The same, with the functions that write to an object they are given, which a pure one may do. `workers` read the
/// functions.
#[must_use]
pub fn purity_and_writers(
    model: &Model<'_>,
    reach: &Reach,
    targets: &Targets,
    workers: &dyn Workers,
) -> (Purities, BTreeSet<FunctionId>) {
    let protocols = protocols(model);
    let functions: Vec<FunctionId> = reach.functions.iter().copied().collect();
    let own = in_parallel(workers, functions.len(), |at| own_effects(model, functions[at], targets, &protocols));
    let mut effects: BTreeMap<FunctionId, Effects> = functions.into_iter().zip(own).collect();
    // What a function does grows with what it calls, so this ends.
    loop {
        let mut changed = false;
        for id in &reach.functions {
            let grown = with_calls(model, *id, &effects);
            let known = &effects[id];
            if grown.purity != known.purity
                || grown.writes != known.writes
                || grown.writes_arguments != known.writes_arguments
                || grown.calls_arguments != known.calls_arguments
            {
                effects.insert(*id, grown);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let is_impure = |e: &Effects| e.calls_arguments || !e.writes.is_empty();
    let decided = |e: &Effects| if is_impure(e) { Purity::Impure } else { e.purity.unwrap_or(Purity::Pure) };
    let writers = effects.iter().filter(|(_, e)| e.writes_arguments).map(|(id, _)| *id).collect();
    (effects.iter().map(|(id, e)| (*id, decided(e))).collect(), writers)
}

/// The effects of `id` with those of what it calls.
fn with_calls(model: &Model<'_>, id: FunctionId, effects: &BTreeMap<FunctionId, Effects>) -> Effects {
    let mut out = effects[&id].clone();
    for call in out.calls.clone() {
        // An accessor of a class without instances never runs.
        let Some(called) = effects.get(&call.function) else { continue };
        out.add(model, id, called, call.gives_outside);
        if !called.calls_arguments {
            continue;
        }
        out.calls_arguments |= call.given.forwards;
        if call.given.has_unknown {
            out.purity = Some(Purity::Impure);
        }
        for given in call.given.functions.iter().filter_map(|f| effects.get(f)) {
            // It gets what the other arguments hold, which may be an object of a module.
            out.add(model, id, given, true);
            if given.calls_arguments {
                // What it is called with is not known here.
                out.purity = Some(Purity::Impure);
            }
        }
    }
    out
}

impl Effects {
    /// Adds to the effects of `id` those of `called`, which runs in it.
    fn add(&mut self, model: &Model<'_>, id: FunctionId, called: &Self, gives_outside: bool) {
        self.purity = self.purity.max(called.purity);
        if called.writes_arguments {
            if gives_outside {
                self.purity = Some(Purity::Impure);
            }
            self.writes_arguments = true;
        }
        // A closure may assign the variables of this function, which are part of computing its result.
        self.writes.extend(called.writes.iter().copied().filter(|s| model.owner(*s) != Some(id)));
    }
}

/// Where an object comes from.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Origin {
    /// Made here, and not yet reachable from anywhere else.
    Fresh,
    /// Given by the caller.
    Given,
    /// Anywhere else.
    Outside,
}

/// A protocol of the language some function of the program implements: a value then may run its code where the
/// program names no call.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Protocol {
    /// The conversion to a string or a number.
    Convert,
    /// Iteration.
    Iterate,
    /// `then`, which `await` calls.
    Settle,
    /// An object literal has a getter, which a copy of the object runs.
    Copy,
}

/// Whether the function `name` of the library, or of `library`, reads every property of what it is given.
fn copies(library: Option<&str>, name: &str) -> bool {
    natives::lists_values(name) || matches!(name, "packed" | "toJsonText") || matches!(library, Some("Object" | "JSON"))
}

fn protocols(model: &Model<'_>) -> BTreeSet<Protocol> {
    let of = |f: &crate::model::FunctionInfo<'_>| match &*f.name {
        "toString" | "toLocaleString" | "valueOf" | "toJSON" | "[Symbol.toPrimitive]" => Some(Protocol::Convert),
        "[Symbol.iterator]" | "[Symbol.asyncIterator]" => Some(Protocol::Iterate),
        "then" => Some(Protocol::Settle),
        // The text of an error or of an object reads them.
        "name" | "message" | "[Symbol.toStringTag]" if f.kind == FunctionKind::Getter && f.class.is_some() => {
            Some(Protocol::Convert)
        }
        _ if f.is_generator => Some(Protocol::Iterate),
        _ if f.kind == FunctionKind::Getter && f.class.is_none() => Some(Protocol::Copy),
        _ => None,
    };
    // The code of the toolchain changes nothing: the text of an error is made of its name and its message.
    let is_own = |f: &&crate::model::FunctionInfo<'_>| !model.program.declares_natives(f.node.file);
    model.functions.iter().filter(is_own).filter_map(of).collect()
}

struct Reader<'m, 'p> {
    model: &'m Model<'p>,
    targets: &'m Targets,
    protocols: &'m BTreeSet<Protocol>,
    id: FunctionId,
    file: usize,
    /// The variables that only ever hold an object made here.
    fresh: BTreeSet<SymbolId>,
    out: Effects,
}

fn own_effects(model: &Model<'_>, id: FunctionId, targets: &Targets, protocols: &BTreeSet<Protocol>) -> Effects {
    let info = &model.functions[id];
    let fresh = fresh_variables(model, id);
    let mut reader = Reader { model, targets, protocols, id, file: info.node.file, fresh, out: Effects::default() };
    if info.kind == FunctionKind::Module {
        reader.at_least(Purity::Impure);
    }
    for (symbol, how) in &model.uses[id].names {
        reader.name(*symbol, *how);
    }
    for call in &model.uses[id].calls {
        reader.call(call);
    }
    reader.accessors();
    for component in &model.uses[id].components {
        match model.function_of(*component) {
            Some(function) => reader.out.calls.push(Call { function, gives_outside: true, given: Given::unknown() }),
            None => reader.at_least(Purity::Impure),
        }
    }
    for param in &info.params {
        match param {
            Param::Pattern(pat) => reader.pat(pat),
            Param::FieldDefault(assign) => reader.expr(&assign.right),
            Param::Field(_) => {}
        }
    }
    match info.body {
        Body::Module(_) => {}
        Body::Block(stmts) => stmts.iter().for_each(|s| reader.stmt(s)),
        Body::Expr(expr) => reader.expr(expr),
        Body::Class(class) => {
            class.body.iter().filter_map(crate::collect::instance_initializer).for_each(|e| reader.expr(e));
            for member in &class.body {
                if let ClassMember::Constructor(constructor) = member {
                    constructor.body.iter().flat_map(|b| &b.stmts).for_each(|s| reader.stmt(s));
                }
            }
        }
    }
    reader.out
}

/// The variables of `id` declared with an object made there and never assigned again.
fn fresh_variables(model: &Model<'_>, id: FunctionId) -> BTreeSet<SymbolId> {
    struct Found<'m, 'p>(&'m Model<'p>, usize, BTreeSet<SymbolId>);
    impl<'a> Visit<'a> for Found<'_, '_> {
        fn decl(&mut self, decl: &'a Decl) {
            if let Decl::Var(var) = decl {
                var.decls.iter().for_each(|d| self.declarator(d));
            }
        }
        fn expr(&mut self, _: &'a Expr) {}
        fn pat(&mut self, _: &'a Pat) {}
    }
    impl Found<'_, '_> {
        fn declarator(&mut self, declarator: &VarDeclarator) {
            let (Pat::Ident(name), Some(init)) = (&declarator.name, declarator.init.as_deref()) else {
                return;
            };
            let made = matches!(peel(init), Expr::Object(_) | Expr::Array(_) | Expr::New(_));
            let symbol = self.0.declared(self.1, &name.id).filter(|s| made && !self.0.assigned.contains(s));
            self.2.extend(symbol);
        }
    }
    let info = &model.functions[id];
    let mut found = Found(model, info.node.file, BTreeSet::new());
    match info.body {
        Body::Block(stmts) => stmts.iter().for_each(|s| found.stmt(s)),
        Body::Class(class) => {
            for member in &class.body {
                if let ClassMember::Constructor(constructor) = member {
                    constructor.body.iter().flat_map(|b| &b.stmts).for_each(|s| found.stmt(s));
                }
            }
        }
        Body::Module(_) | Body::Expr(_) => {}
    }
    found.2
}

impl Reader<'_, '_> {
    fn at_least(&mut self, purity: Purity) {
        self.out.purity = self.out.purity.max(Some(purity));
    }

    fn name(&mut self, symbol: SymbolId, how: NameUse) {
        let info = &self.model.program.symbols[symbol];
        if !self.model.is_global(symbol) {
            if how == NameUse::Written && self.model.owner(symbol) != Some(self.id) {
                self.out.writes.insert(symbol);
            }
            return;
        }
        if how == NameUse::Written {
            return self.at_least(Purity::Impure);
        }
        let is_code = self.model.function_of(symbol).is_some()
            || self.model.class_symbols.contains_key(&symbol)
            || self.model.program.declares_natives(info.file);
        // A binding never assigned that holds no object has the same value whenever it is read.
        let constant =
            !self.model.assigned.contains(&symbol) && !crate::repr::is_mutable(&self.model.program.types, info.ty);
        if !is_code && !constant {
            self.at_least(Purity::ReadsOnly);
        }
    }

    /// Where the object `expr` gives comes from; `deep` for one read from another.
    fn origin(&self, expr: &Expr) -> Origin {
        match peel(expr) {
            Expr::Object(_) | Expr::Array(_) | Expr::New(_) => Origin::Fresh,
            Expr::This(_) => Origin::Given,
            Expr::Ident(ident) => match self.model.symbol(self.file, ident) {
                Some(symbol) if self.fresh.contains(&symbol) => Origin::Fresh,
                Some(symbol) if self.is_parameter(symbol) => Origin::Given,
                _ => Origin::Outside,
            },
            // What an object given holds is the caller's; what a new one holds may be anyone's.
            Expr::Member(member) => match self.origin(&member.obj) {
                Origin::Given => Origin::Given,
                _ => Origin::Outside,
            },
            _ => Origin::Outside,
        }
    }

    fn is_parameter(&self, symbol: SymbolId) -> bool {
        let info = &self.model.program.symbols[symbol];
        let is_own = self.model.owner(symbol) == Some(self.id);
        is_own && info.kind == rtc_types::ir::SymbolKind::Parameter && !self.model.assigned.contains(&symbol)
    }

    fn writes_to(&mut self, object: &Expr) {
        let makes = self.model.functions[self.id].kind == FunctionKind::Constructor;
        match self.origin(object) {
            Origin::Fresh => {}
            Origin::Given if makes && matches!(peel(object), Expr::This(_)) => {}
            Origin::Given => self.out.writes_arguments = true,
            Origin::Outside => self.at_least(Purity::Impure),
        }
    }

    /// The accessors of the members it reads and writes, which are calls.
    fn accessors(&mut self) {
        for member in &self.model.uses[self.id].members {
            let is_accessor = |f: &FunctionId| {
                let info = &self.model.functions[*f];
                matches!(info.kind, FunctionKind::Getter | FunctionKind::Setter) && info.name == member.name
            };
            let found = (0..self.model.functions.len()).filter(is_accessor);
            self.out.calls.extend(found.map(|function| Call {
                function,
                gives_outside: true,
                given: Given::unknown(),
            }));
        }
    }

    /// `expr` is turned into text or a number, which a class of the program may do with its own code.
    fn converts(&mut self, expr: &Expr) {
        let ty = self.model.program.type_of(self.file, expr);
        if self.protocols.contains(&Protocol::Convert) && !self.is_text(ty) {
            self.at_least(Purity::Impure);
        }
    }

    /// Whether turning a value of type `ty` into text runs no code of the program.
    fn is_text(&self, ty: Option<TypeId>) -> bool {
        let types = &self.model.program.types;
        let holds_text = |ty: TypeId| {
            types.members(ty).into_iter().all(|m| match types.get(m) {
                Type::Array { element, .. } => !crate::repr::is_mutable(types, *element),
                Type::Tuple { elements, .. } => elements.iter().all(|e| !crate::repr::is_mutable(types, *e)),
                _ => true,
            })
        };
        is_core_value(self.model, ty) && ty.is_some_and(holds_text)
    }

    /// `expr` is iterated, which an object that is not of the language core does with its own code.
    fn iterates(&mut self, expr: &Expr) {
        if self.protocols.contains(&Protocol::Iterate)
            && !is_core_value(self.model, self.model.program.type_of(self.file, expr))
        {
            self.at_least(Purity::Impure);
        }
    }

    /// Whether the object `expr` gives, or one it holds, may be from outside this function and its arguments.
    fn gives_outside(&self, expr: &Expr) -> bool {
        let types = &self.model.program.types;
        let ty = self.model.program.type_of(self.file, expr);
        match self.origin(expr) {
            Origin::Given => false,
            Origin::Fresh => ty.is_none_or(|ty| crate::repr::holds_mutable(types, ty)),
            Origin::Outside => ty.is_none_or(|ty| crate::repr::is_mutable(types, ty)),
        }
    }

    fn call(&mut self, call: &crate::uses::CallSite<'_>) {
        if call.is_new()
            && let Some(Named::Class(class)) = call.callee().and_then(|callee| self.model.named(self.file, callee))
            && self.model.has_then(class)
        {
            // The place that takes the object for a promise calls its `then`.
            self.at_least(Purity::Impure);
        }
        let Some(decision) = self.targets.calls.get(&call.node) else { return self.at_least(Purity::Impure) };
        let receiver = call.callee().and_then(callee_member).map(|m| m.obj.as_ref());
        match &decision.target {
            Target::Native => self.native(call, receiver),
            Target::Value if call.callee().is_some_and(|callee| self.forwards(callee)) => {
                self.out.calls_arguments = true;
            }
            Target::Value | Target::Mixed(_) => self.at_least(Purity::Impure),
            target => {
                let gives_outside = call.arguments().into_iter().chain(receiver).any(|e| self.gives_outside(e));
                let given = self.given(call);
                let called = |function| Call { function, gives_outside, given: given.clone() };
                self.out.calls.extend(target.functions().into_iter().map(called));
            }
        }
    }

    fn native(&mut self, call: &crate::uses::CallSite<'_>, receiver: Option<&Expr>) {
        let member = call.callee().and_then(callee_member).and_then(|m| member_name(&m.prop));
        let library = receiver.and_then(|r| match self.model.named(self.file, r) {
            Some(Named::Native(name)) => Some(name),
            _ => None,
        });
        let name = match call.callee().map(peel) {
            Some(Expr::Ident(ident)) => ident.sym.to_string(),
            _ => String::new(),
        };
        let reads_clock = matches!(
            (library.as_deref(), member.as_deref()),
            (Some("Math"), Some("random")) | (Some("Date" | "performance"), Some("now"))
        ) || matches!(&*name, "mathRandom" | "dateNow")
            || (call.is_new() && name == "Date" && call.arguments().is_empty());
        if reads_clock {
            return self.at_least(Purity::ReadsOnly);
        }
        let native: Native = match (&library, &member) {
            _ if call.is_super() => natives::constructor("Error"),
            _ if call.is_new() => natives::constructor(&name),
            (Some(library), Some(member)) => natives::static_member(library, member),
            (None, Some(member)) => natives::method(member).unwrap_or(natives::OPAQUE),
            _ => natives::function(&name),
        };
        if !native.pure {
            return self.at_least(Purity::Impure);
        }
        let member = member.unwrap_or_default();
        if let Some(receiver) = receiver.filter(|_| library.is_none() && natives::changes_receiver(&member, native)) {
            self.writes_to(receiver);
        }
        if receiver.is_none() && natives::changes_first(native) {
            call.arguments().into_iter().take(1).for_each(|first| self.writes_to(first));
        }
        let reads_text = native.result == Returned::String
            || (receiver.is_none() && name != "captureStack")
            || matches!(&*member, "sort" | "toSorted");
        let given: Vec<&Expr> = call.arguments().into_iter().chain(receiver.filter(|_| library.is_none())).collect();
        if reads_text && !call.is_new() {
            for expr in given {
                self.converts(expr);
            }
        }
        if self.protocols.contains(&Protocol::Copy) && copies(library.as_deref(), &name) {
            self.at_least(Purity::Impure);
        }
        if native.callback.is_some() {
            self.callbacks(call);
        }
    }

    /// The functions given to native code run here.
    fn callbacks(&mut self, call: &crate::uses::CallSite<'_>) {
        let given = self.given(call);
        self.out.calls_arguments |= given.forwards;
        if given.has_unknown {
            self.at_least(Purity::Impure);
        }
        // They get what the receiver holds, which may be an object of a module.
        let called = |function| Call { function, gives_outside: true, given: Given::unknown() };
        self.out.calls.extend(given.functions.into_iter().map(called));
    }

    /// Whether `expr` is a parameter of this function.
    fn forwards(&self, expr: &Expr) -> bool {
        matches!(peel(expr), Expr::Ident(i) if self.model.symbol(self.file, i).is_some_and(|s| self.is_parameter(s)))
    }

    /// The functions among the arguments of `call`.
    fn given(&self, call: &crate::uses::CallSite<'_>) -> Given {
        let mut out = Given::default();
        for argument in call.arguments() {
            let node = match peel(argument) {
                Expr::Arrow(arrow) => Some(arrow.span),
                Expr::Fn(f) => Some(f.function.span),
                _ => None,
            };
            let written = node.and_then(|span| self.model.function_at(crate::model::Node::new(self.file, span)));
            let named = match self.model.named(self.file, argument) {
                Some(Named::Function(id)) => Some(id),
                _ => None,
            };
            let ty = self.model.program.type_of(self.file, argument);
            match written.or(named) {
                Some(function) => out.functions.push(function),
                None if ty.is_some_and(|ty| !crate::repr::may_be_called(&self.model.program.types, ty)) => {}
                None if self.forwards(argument) => out.forwards = true,
                None => out.has_unknown = true,
            }
        }
        out
    }
}

impl<'a> Visit<'a> for Reader<'_, '_> {
    fn decl(&mut self, decl: &'a Decl) {
        match decl {
            Decl::Var(_) => rtc_types::walk::walk_decl(self, decl),
            Decl::Class(class) => self.class(&class.class),
            // The end of its scope disposes of the value.
            Decl::Using(_) => self.at_least(Purity::Impure),
            // A function declared here runs when something calls it.
            _ => {}
        }
    }

    fn function(&mut self, _: &'a rtc_swc::ast::Function) {}

    /// The members of a class run when something calls them; its statics, here.
    fn class(&mut self, class: &'a rtc_swc::ast::Class) {
        for member in &class.body {
            match member {
                ClassMember::StaticBlock(_) => self.at_least(Purity::Impure),
                ClassMember::ClassProp(p) if p.is_static => p.value.iter().for_each(|e| self.expr(e)),
                ClassMember::PrivateProp(p) if p.is_static => p.value.iter().for_each(|e| self.expr(e)),
                _ => {}
            }
        }
    }

    fn stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::ForOf(looping) => {
                self.iterates(&looping.right);
                if looping.is_await || matches!(looping.left, ForHead::UsingDecl(_)) {
                    self.at_least(Purity::Impure);
                }
            }
            Stmt::For(looping) if matches!(looping.init, Some(VarDeclOrExpr::UsingDecl(_))) => {
                self.at_least(Purity::Impure);
            }
            _ => {}
        }
        walk_stmt(self, stmt);
    }

    fn pat(&mut self, pat: &'a Pat) {
        match pat {
            Pat::Array(_) if self.protocols.contains(&Protocol::Iterate) => self.at_least(Purity::Impure),
            Pat::Expr(target) => self.target(target),
            _ => {}
        }
        walk_pat(self, pat);
    }

    fn jsx(&mut self, element: &'a JSXElement) {
        if !matches!(element.opening.name, JSXElementName::Ident(_)) {
            self.at_least(Purity::Impure);
        }
        walk_jsx(self, element);
    }

    fn expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Arrow(_) | Expr::Fn(_) => return,
            Expr::Class(class) => return self.class(&class.class),
            Expr::Ident(ident) => {
                if let Named::Native(name) = self.model.named_ident(self.file, ident)
                    && !natives::is_constant(&name)
                {
                    self.at_least(Purity::ReadsOnly);
                }
            }
            Expr::Assign(assign) => self.assignment(assign),
            Expr::Update(update) => self.target(&update.arg),
            Expr::Unary(unary) if matches!(unary.op, UnaryOp::Plus | UnaryOp::Minus | UnaryOp::Tilde) => {
                self.converts(&unary.arg);
            }
            Expr::Tpl(template) => template.exprs.iter().for_each(|e| self.converts(e)),
            Expr::Bin(binary) if CONVERTING.contains(&binary.op) => {
                self.converts(&binary.left);
                self.converts(&binary.right);
            }
            Expr::Array(array) => {
                array.elems.iter().flatten().filter(|e| e.spread.is_some()).for_each(|e| self.iterates(&e.expr));
            }
            // The place that takes the object for a promise calls its `then`.
            Expr::Object(object) if self.model.gives_then(self.file, object) => self.at_least(Purity::Impure),
            Expr::Object(object) if self.protocols.contains(&Protocol::Copy) => {
                if object.props.iter().any(|p| matches!(p, PropOrSpread::Spread(_))) {
                    self.at_least(Purity::Impure);
                }
            }
            // The code that asks for the next value runs there.
            Expr::Yield(_) => self.at_least(Purity::Impure),
            Expr::Await(_) if self.protocols.contains(&Protocol::Settle) => self.at_least(Purity::Impure),
            _ => {}
        }
        walk_expr(self, expr);
    }
}

/// The operators that turn an object into a string or a number.
const CONVERTING: [BinaryOp; 5] = [BinaryOp::Add, BinaryOp::Lt, BinaryOp::LtEq, BinaryOp::Gt, BinaryOp::GtEq];

impl Reader<'_, '_> {
    /// A place written to, other than by a plain assignment to a name.
    fn target(&mut self, target: &Expr) {
        match peel(target) {
            // The names a function writes are among its uses.
            Expr::Ident(_) => {}
            Expr::Member(member) => self.writes_to(&member.obj),
            _ => self.at_least(Purity::Impure),
        }
    }

    fn assignment(&mut self, assign: &AssignExpr) {
        match &assign.left {
            AssignTarget::Simple(SimpleAssignTarget::Ident(_)) => {}
            AssignTarget::Simple(SimpleAssignTarget::Member(member)) => self.writes_to(&member.obj),
            AssignTarget::Simple(SimpleAssignTarget::Paren(e)) => self.target(&e.expr),
            AssignTarget::Simple(SimpleAssignTarget::TsAs(e)) => self.target(&e.expr),
            AssignTarget::Simple(SimpleAssignTarget::TsNonNull(e)) => self.target(&e.expr),
            AssignTarget::Simple(_) => self.at_least(Purity::Impure),
            // The names and the members inside are read as patterns.
            AssignTarget::Pat(AssignTargetPat::Array(_)) => self.iterates(&assign.right),
            AssignTarget::Pat(_) => {}
        }
        if assign.op == AssignOp::AddAssign {
            self.converts(&assign.right);
        }
    }
}
