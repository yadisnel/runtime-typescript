//! Reads a function into the operations of [`Flow`]: its statements and its expressions. Values that are not
//! references (numbers, booleans) have no node. `lower_calls.rs` reads the calls.

use std::collections::HashMap;

use rtc_swc::ast::{
    AssignOp, BinaryOp, Class, ClassMember, Decl, DefaultDecl, Expr, ForHead, JSXAttrOrSpread, JSXAttrValue,
    JSXElement, JSXElementChild, JSXExpr, Lit, ModuleDecl, ModuleItem, ObjectLit, OptChainBase, Pat, Prop,
    PropOrSpread, RestPat, Stmt, UnaryOp, UsingDecl, VarDecl, VarDeclOrExpr,
};
use rtc_swc::common::Spanned;
use rtc_types::intern::{Type, TypeId, well_known};
use rtc_types::ir::SymbolId;

use crate::compat::may_be_promise;
use crate::escape::facts::{Facts, holds_nothing};
use crate::escape::graph::{Label, Level, Reason, Var};
use crate::escape::ops::{AllocationKind, Flow, Join, Op, SiteOp};
use crate::model::{Body, FunctionId, FunctionKind, Model, Node, Param, peel};
use crate::repr::Repr;
use crate::shapes::rest_type;
use crate::uses::CallForm;

/// The reader of one function.
pub(crate) struct Lower<'m, 'p> {
    pub model: &'m Model<'p>,
    pub facts: &'m Facts,
    pub id: FunctionId,
    pub file: usize,
    pub flow: Flow,
    labels: HashMap<Label, Var>,
    /// The receiver.
    pub this: Var,
    /// Where what is thrown goes: the result of the function, or the `catch` around.
    pub thrown: Var,
    /// Every module binding and everything they hold.
    pub global: Var,
    pub loops: u32,
    /// The call that is a statement, until it is read.
    pub unused: Option<Node>,
}

/// The operations of function `id`.
pub(crate) fn lower(model: &Model<'_>, facts: &Facts, id: FunctionId) -> Flow {
    let info = &model.functions[id];
    let mut lower = Lower {
        model,
        facts,
        id,
        file: info.node.file,
        flow: Flow::default(),
        labels: HashMap::new(),
        this: 0,
        thrown: 0,
        global: 0,
        loops: 0,
        unused: None,
    };
    lower.global = lower.var();
    let global = lower.global;
    lower.push(Op::Raise(global, Level::Core, Reason::ModuleBinding, true));
    lower.push(Op::Unknown(global));
    lower.this = if info.kind == FunctionKind::Module { global } else { lower.label(Label::This) };
    lower.thrown = lower.label(Label::Throw);
    lower.receiver();
    lower.frame();
    lower.parameters();
    lower.body();
    lower.cells();
    lower.flow
}

impl<'p> Lower<'_, 'p> {
    pub fn push(&mut self, op: Op) {
        self.flow.ops.push(op);
    }

    pub fn var(&mut self) -> Var {
        self.flow.vars += 1;
        self.flow.vars - 1
    }

    pub fn label(&mut self, label: Label) -> Var {
        if let Some(var) = self.labels.get(&label) {
            return *var;
        }
        let var = self.var();
        self.labels.insert(label, var);
        self.flow.labels.push((label, var));
        var
    }

    /// The `this` of a function that is no method of a class: `call` gives it one that this analysis does not see, so
    /// what the function keeps there goes to the heap.
    fn receiver(&mut self) {
        let info = &self.model.functions[self.id];
        let is_own = matches!(info.kind, FunctionKind::Function | FunctionKind::Method) && info.class.is_none();
        if is_own && self.model.uses_this(self.id) {
            self.push(Op::Raise(self.this, Level::Core, Reason::UnknownCaller, true));
        }
    }

    /// The state of a function that suspends: its task holds that of an `async` one, its generator object that of a
    /// generator, and it holds every value of the function.
    fn frame(&mut self) {
        let info = &self.model.functions[self.id];
        if info.is_generator {
            return self.generator_frame();
        }
        if !info.is_async {
            return;
        }
        let result = self.label(Label::Return);
        let frame = self.label(Label::Task);
        let state = self.site(info.node, AllocationKind::State);
        self.push(Op::Hold(state, frame));
        // What settles the promise is in its value, so the promise may live longer than the state.
        let given = self.site(info.node, AllocationKind::Promise);
        self.push(Op::Flow(given, result));
        // The promise that rejects holds the error.
        self.push(Op::Hold(self.thrown, given));
        if self.model.program.thenables.is_some() {
            // An object with a `then` that the function returns settles the promise when it is settled.
            self.push(Op::Raise(given, Level::Core, Reason::Native, true));
        }
        self.flow.frame = Some(frame);
    }

    pub fn site(&mut self, node: Node, kind: AllocationKind) -> Var {
        let var = self.var();
        self.flow.sites.push(SiteOp { var, node, kind, in_loop: self.loops > 0 });
        var
    }

    pub fn node(&self, spanned: &impl Spanned) -> Node {
        Node::new(self.file, spanned.span())
    }

    pub fn type_of(&self, expr: &Expr) -> Option<TypeId> {
        self.model.program.type_of(self.file, expr)
    }

    /// Whether a value of type `ty` may refer to memory.
    pub fn is_reference(&self, ty: Option<TypeId>) -> bool {
        fn holds(repr: &Repr) -> bool {
            match repr {
                Repr::Pointer | Repr::Closure | Repr::BigInt | Repr::Any => true,
                Repr::Optional(value) => holds(value),
                Repr::Union(members) => members.iter().any(holds),
                _ => false,
            }
        }
        let types = &self.model.program.types;
        let is_nothing =
            |ty: &TypeId| matches!(types.get(*ty), Type::Null | Type::Undefined | Type::Void | Type::Never);
        ty.is_none_or(|ty| !types.members(ty).iter().all(is_nothing) && holds(&Repr::of(types, ty)))
    }

    /// The node of a binding: a variable of this function or of one around it, or the one of the module bindings. What
    /// goes to one that nothing reads is kept by nobody.
    pub fn symbol(&mut self, symbol: SymbolId) -> Var {
        if self.facts.unread.contains(&symbol) {
            return self.var();
        }
        if self.model.is_global(symbol) {
            return self.global;
        }
        if self.model.owner(symbol) != Some(self.id) {
            return self.label(Label::Captured(symbol));
        }
        if let Some(var) = self.flow.variables.get(&symbol) {
            return *var;
        }
        let var = self.var();
        self.flow.variables.insert(symbol, var);
        var
    }

    /// The value of the rest parameter `rest`: `given`, the array the caller makes, or a tuple with its elements.
    fn rest_parameter(&mut self, rest: &RestPat, given: Var) -> Var {
        let of = rest_type(self.model, self.file, rest).map(|ty| self.model.program.types.get(ty));
        if of.is_none_or(|of| matches!(of, Type::Array { .. })) {
            return given;
        }
        let tuple = self.site(self.node(rest), AllocationKind::Array);
        let element = self.load(given);
        self.push(Op::Store { value: element, object: tuple });
        // A type parameter may stand for an array too.
        let either = self.var();
        self.push(Op::Flow(tuple, either));
        self.push(Op::Flow(given, either));
        either
    }

    fn parameters(&mut self) {
        let params = self.model.functions[self.id].params.clone();
        for (index, param) in params.iter().enumerate() {
            let given = self.label(Label::Param(index));
            match param {
                // The caller makes the array of the extra arguments, and the function its tuple.
                Param::Pattern(Pat::Rest(rest)) => {
                    let value = self.rest_parameter(rest, given);
                    self.pattern(&rest.arg, Some(value));
                }
                Param::Pattern(pat) => self.pattern(pat, Some(given)),
                Param::Field(binding) => {
                    if let Some(symbol) = self.model.declared(self.file, &binding.id) {
                        let var = self.symbol(symbol);
                        self.push(Op::Flow(given, var));
                    }
                    self.push(Op::Store { value: given, object: self.this });
                }
                Param::FieldDefault(assign) => {
                    let whole = self.var();
                    self.push(Op::Flow(given, whole));
                    if let Some(value) = self.expr(&assign.right) {
                        self.push(Op::Flow(value, whole));
                    }
                    self.pattern(&assign.left, Some(whole));
                    self.push(Op::Store { value: whole, object: self.this });
                }
            }
        }
    }

    fn body(&mut self) {
        match self.model.functions[self.id].body {
            Body::Module(module) => module.body.iter().for_each(|item| self.item(item)),
            Body::Block(stmts) => self.stmts(stmts),
            Body::Expr(expr) => self.returned(expr),
            Body::Class(class) => self.constructor(class),
        }
    }

    /// The initializers of the fields, then the written constructor, or the call of the base's that stands for it.
    fn constructor(&mut self, class: &'p Class) {
        let written = class.body.iter().find_map(|m| match m {
            ClassMember::Constructor(c) => c.body.as_ref(),
            _ => None,
        });
        if written.is_none() && class.super_class.is_some() {
            self.implicit_super(class);
        }
        for value in class.body.iter().filter_map(crate::collect::instance_initializer) {
            if let Some(value) = self.expr(value) {
                self.push(Op::Store { value, object: self.this });
            }
        }
        if let Some(body) = written {
            self.stmts(&body.stmts);
        }
    }

    /// A captured variable that is assigned lives in a cell its closures share, as long as the longest of them.
    fn cells(&mut self) {
        for (symbol, var) in self.flow.variables.clone() {
            if !self.facts.is_captured(symbol) {
                continue;
            }
            self.flow.captured.push(symbol);
            if self.model.assigned.contains(&symbol) {
                let info = &self.model.program.symbols[symbol];
                let node = Node::new(info.file, info.decl);
                self.flow.sites.push(SiteOp { var, node, kind: AllocationKind::Cell, in_loop: false });
            }
        }
    }

    fn item(&mut self, item: &'p ModuleItem) {
        match item {
            ModuleItem::Stmt(stmt) => self.stmt(stmt),
            ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => self.decl(&export.decl),
            ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultExpr(export)) => {
                let value = self.expr(&export.expr);
                self.keep_in_module(value);
            }
            ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultDecl(export)) => match &export.decl {
                DefaultDecl::Class(class) => self.class(&class.class),
                DefaultDecl::Fn(f) if f.ident.is_none() => {
                    let value = self.function(self.node(f.function.as_ref()));
                    self.keep_in_module(value);
                }
                _ => {}
            },
            ModuleItem::ModuleDecl(_) => {}
        }
    }

    pub fn keep_in_module(&mut self, value: Option<Var>) {
        if let Some(value) = value {
            self.push(Op::Flow(value, self.global));
        }
    }

    fn stmts(&mut self, stmts: &'p [Stmt]) {
        let around = self.thrown;
        for stmt in stmts {
            if matches!(stmt, Stmt::Decl(Decl::Using(_))) {
                self.suppressing();
            }
            self.stmt(stmt);
        }
        self.thrown = around;
    }

    /// From here on, what is thrown leaves by the end of a `using`, whose disposal may throw too: the runtime makes a
    /// `SuppressedError` in the heap that holds both errors, which may be of that class themselves.
    fn suppressing(&mut self) {
        let thrown = self.var();
        self.push(Op::Flow(thrown, self.thrown));
        self.push(Op::Store { value: thrown, object: thrown });
        self.push(Op::Raise(thrown, Level::Core, Reason::Native, true));
        self.thrown = thrown;
    }

    fn stmt(&mut self, stmt: &'p Stmt) {
        match stmt {
            Stmt::Block(block) => self.stmts(&block.stmts),
            Stmt::Expr(e) => self.evaluate(&e.expr),
            Stmt::Decl(decl) => self.decl(decl),
            Stmt::Return(ret) => ret.arg.iter().for_each(|e| self.returned(e)),
            Stmt::Throw(throw) => {
                if let Some(value) = self.expr(&throw.arg) {
                    self.push(Op::Flow(value, self.thrown));
                    self.push(Op::Raise(value, Level::Request, Reason::Stored, false));
                }
            }
            Stmt::If(branch) => {
                self.expr(&branch.test);
                self.stmt(&branch.cons);
                branch.alt.iter().for_each(|s| self.stmt(s));
            }
            Stmt::Labeled(labeled) => self.stmt(&labeled.body),
            Stmt::Switch(switch) => {
                self.expr(&switch.discriminant);
                for case in &switch.cases {
                    case.test.iter().for_each(|e| self.evaluate(e));
                    self.stmts(&case.cons);
                }
            }
            Stmt::Try(attempt) => self.attempt(attempt),
            _ => {
                let around = self.thrown;
                if is_using_loop(stmt) {
                    self.suppressing();
                }
                self.looping(stmt);
                self.thrown = around;
            }
        }
    }

    fn attempt(&mut self, attempt: &'p rtc_swc::ast::TryStmt) {
        let outer = self.thrown;
        if let Some(handler) = &attempt.handler {
            let caught = self.var();
            self.thrown = caught;
            self.stmts(&attempt.block.stmts);
            self.thrown = outer;
            if let Some(param) = &handler.param {
                self.pattern(param, Some(caught));
            }
            self.stmts(&handler.body.stmts);
        } else {
            self.stmts(&attempt.block.stmts);
        }
        attempt.finalizer.iter().for_each(|f| self.stmts(&f.stmts));
    }

    fn looping(&mut self, stmt: &'p Stmt) {
        if let Stmt::For(looping) = stmt {
            match &looping.init {
                Some(VarDeclOrExpr::VarDecl(var)) => self.variables(var),
                Some(VarDeclOrExpr::UsingDecl(using)) => self.using(using),
                Some(VarDeclOrExpr::Expr(e)) => self.evaluate(e),
                None => {}
            }
        }
        // What a loop goes over is made once, before it.
        let source = match stmt {
            Stmt::ForOf(looping) => self.expr(&looping.right),
            Stmt::ForIn(looping) => self.expr(&looping.right),
            _ => None,
        };
        self.loops += 1;
        match stmt {
            Stmt::While(looping) => {
                self.expr(&looping.test);
                self.stmt(&looping.body);
            }
            Stmt::DoWhile(looping) => {
                self.stmt(&looping.body);
                self.expr(&looping.test);
            }
            Stmt::For(looping) => {
                looping.test.iter().chain(&looping.update).for_each(|e| self.evaluate(e));
                self.stmt(&looping.body);
            }
            Stmt::ForOf(looping) => {
                let element = if looping.is_await {
                    self.awaited_element(source)
                } else {
                    source.map(|source| self.iterated(source, self.type_of(&looping.right)))
                };
                self.head(&looping.left, element);
                self.stmt(&looping.body);
            }
            Stmt::ForIn(looping) => {
                self.head(&looping.left, None);
                self.stmt(&looping.body);
            }
            _ => {}
        }
        self.loops -= 1;
    }

    fn head(&mut self, head: &'p ForHead, element: Option<Var>) {
        match head {
            ForHead::VarDecl(var) => var.decls.iter().for_each(|d| self.pattern(&d.name, element)),
            ForHead::UsingDecl(using) => using.decls.iter().for_each(|d| {
                self.pattern(&d.name, element);
                self.dispose(element);
            }),
            ForHead::Pat(pat) => self.pattern(pat, element),
        }
    }

    fn using(&mut self, using: &'p UsingDecl) {
        for declarator in &using.decls {
            let value = declarator.init.as_deref().and_then(|e| self.expr(e));
            self.pattern(&declarator.name, value);
            self.dispose(value);
        }
    }

    fn decl(&mut self, decl: &'p Decl) {
        match decl {
            Decl::Var(var) => self.variables(var),
            Decl::Using(using) => self.using(using),
            Decl::Fn(f) if f.function.body.is_some() => {
                // A function of the module is named, not made; one that captures variables is made here.
                let Some(id) = self.model.function_at(self.node(f.function.as_ref())) else { return };
                if self.facts.has_environment(id) {
                    let closure = self.function(self.model.functions[id].node);
                    if let (Some(closure), Some(symbol)) =
                        (closure, self.model.function_symbol(self.file, &f.ident, id))
                    {
                        let var = self.symbol(symbol);
                        self.push(Op::Flow(closure, var));
                    }
                }
            }
            Decl::Class(c) => self.class(&c.class),
            Decl::TsEnum(e) => e.members.iter().filter_map(|m| m.init.as_deref()).for_each(|e| self.evaluate(e)),
            _ => {}
        }
    }

    fn variables(&mut self, var: &'p VarDecl) {
        for declarator in &var.decls {
            let value = declarator.init.as_deref().and_then(|e| self.expr(e));
            self.pattern(&declarator.name, value);
        }
    }

    /// The parts of a class that run where it is declared, whose statics live as long as the core.
    fn class(&mut self, class: &'p Class) {
        class.decorators.iter().for_each(|d| {
            let value = self.expr(&d.expr);
            self.keep_in_module(value);
        });
        let outer = std::mem::replace(&mut self.this, self.global);
        for member in &class.body {
            let value = match member {
                ClassMember::ClassProp(p) if p.is_static => p.value.as_deref(),
                ClassMember::PrivateProp(p) if p.is_static => p.value.as_deref(),
                ClassMember::AutoAccessor(a) if a.is_static => a.value.as_deref(),
                ClassMember::StaticBlock(block) => {
                    self.stmts(&block.body.stmts);
                    None
                }
                _ => None,
            };
            let value = value.and_then(|v| self.expr(v));
            self.keep_in_module(value);
        }
        self.this = outer;
        // Its members may run whenever it has instances: what they capture lives as long as the core.
        let constructor = self.model.function_at(self.node(class));
        let id = constructor.and_then(|c| self.model.functions[c].class);
        let members = id
            .and_then(|id| self.model.classes[id].as_ref())
            .map(|info| info.methods.iter().filter_map(|m| m.function).chain([info.constructor]).collect::<Vec<_>>());
        for member in members.unwrap_or_default() {
            for symbol in self.facts.captures(member) {
                let var = self.symbol(symbol);
                self.push(Op::Raise(var, Level::Core, Reason::UnknownCaller, true));
            }
        }
    }

    /// The value a function written as an expression makes.
    pub fn function(&mut self, node: Node) -> Option<Var> {
        let id = self.model.function_at(node)?;
        if !self.facts.has_environment(id) {
            let var = self.var();
            self.push(Op::Function(var, id));
            return Some(var);
        }
        let var = self.site(node, AllocationKind::Closure);
        self.push(Op::Function(var, id));
        // It holds what it captures, numbers in their cells included.
        for symbol in self.facts.captures(id) {
            let captured = self.symbol(symbol);
            self.push(Op::Hold(captured, var));
        }
        if self.facts.captures_this(id) {
            self.push(Op::Hold(self.this, var));
        }
        Some(var)
    }

    pub fn load(&mut self, object: Var) -> Var {
        let into = self.var();
        self.push(Op::Load { object, into });
        into
    }

    fn returned(&mut self, expr: &'p Expr) {
        let info = &self.model.functions[self.id];
        if info.is_generator {
            return self.returned_by_generator(expr);
        }
        let around = self.thrown;
        if info.is_async {
            // The promise of the function follows the one it returns, so no `catch` around gets the error of that one.
            let (thrown, out) = (self.var(), self.label(Label::Throw));
            self.push(Op::Flow(thrown, around));
            self.push(Op::Flow(thrown, out));
            self.thrown = thrown;
        }
        let value = self.expr_joined(expr, Join::Returned);
        self.thrown = around;
        let Some(value) = value else { return };
        let result = self.label(Label::Return);
        if info.is_async {
            self.push(Op::Store { value, object: result });
        } else {
            self.push(Op::Flow(value, result));
        }
    }

    /// `expr`, whose value nothing uses.
    fn evaluate(&mut self, expr: &'p Expr) {
        self.unused = matches!(expr, Expr::Call(_)).then(|| self.node(expr));
        self.expr(expr);
    }

    /// `expr`, whose value a statement or another expression uses.
    pub fn expr(&mut self, expr: &'p Expr) -> Option<Var> {
        self.expr_joined(expr, Join::Floating)
    }

    /// `expr`, with how a promise it makes is waited for. The node of its value, or none for one that is not a
    /// reference.
    pub fn expr_joined(&mut self, expr: &'p Expr, join: Join) -> Option<Var> {
        match expr {
            Expr::Paren(e) => return self.expr_joined(&e.expr, join),
            Expr::TsAs(e) => return self.expr_joined(&e.expr, join),
            Expr::TsTypeAssertion(e) => return self.expr_joined(&e.expr, join),
            Expr::TsConstAssertion(e) => return self.expr_joined(&e.expr, join),
            Expr::TsNonNull(e) => return self.expr_joined(&e.expr, join),
            Expr::TsSatisfies(e) => return self.expr_joined(&e.expr, join),
            Expr::TsInstantiation(e) => return self.expr_joined(&e.expr, join),
            Expr::Seq(e) if self.model.program.is_function_object(self.file, e.span) => {
                // The function keeps the object of its properties.
                let parts: Vec<Option<Var>> = e.exprs.iter().map(|part| self.expr(part)).collect();
                return self.either(parts);
            }
            Expr::Seq(e) => {
                let mut last = None;
                for (i, part) in e.exprs.iter().enumerate() {
                    last = if i + 1 == e.exprs.len() { self.expr_joined(part, join) } else { self.expr(part) };
                }
                return last;
            }
            Expr::Cond(e) => {
                self.expr(&e.test);
                let parts = [self.expr_joined(&e.cons, join), self.expr_joined(&e.alt, join)];
                let value = self.either(parts)?;
                return Some(self.bare(value, expr));
            }
            _ => {}
        }
        let value = self.value(expr, self.waited(expr, join));
        let value = value.filter(|_| self.is_reference(self.type_of(expr)) || matches!(expr, Expr::Await(_)))?;
        Some(self.bare(value, expr))
    }

    /// How the promise that `expr` makes is waited for where its value is used as `join` says: a call whose value cannot
    /// be a promise leaves none.
    fn waited(&self, expr: &Expr, join: Join) -> Join {
        let is_call = matches!(expr, Expr::Call(_) | Expr::OptChain(_) | Expr::TaggedTpl(_));
        let is_known = |ty: TypeId| !may_be_promise(&self.model.program.types, ty);
        if join == Join::Floating && is_call && self.type_of(expr).is_some_and(is_known) { Join::Never } else { join }
    }

    /// `value`, the value of `expr`, in a node of its own when it is a text: what holds a text shares nothing with
    /// what else holds it.
    fn bare(&mut self, value: Var, expr: &Expr) -> Var {
        if !holds_nothing(self.model, self.type_of(expr)) {
            return value;
        }
        let own = self.var();
        self.push(Op::Bare(own));
        self.push(Op::Flow(value, own));
        own
    }

    /// The value of one of several expressions.
    fn either(&mut self, parts: impl IntoIterator<Item = Option<Var>>) -> Option<Var> {
        let parts: Vec<Var> = parts.into_iter().flatten().collect();
        if parts.is_empty() {
            return None;
        }
        let into = self.var();
        for part in parts {
            self.push(Op::Flow(part, into));
        }
        Some(into)
    }

    fn value(&mut self, expr: &'p Expr, join: Join) -> Option<Var> {
        match expr {
            Expr::This(_) => Some(self.this),
            Expr::Ident(ident) => self.name(ident),
            Expr::Lit(Lit::Regex(_)) => Some(self.site(self.node(expr), AllocationKind::Native)),
            Expr::Array(array) => {
                let made = self.array_site(expr);
                for element in array.elems.iter().flatten() {
                    let ty = self.type_of(&element.expr);
                    let value = self.expr(&element.expr);
                    let value = value.map(|v| if element.spread.is_some() { self.iterated(v, ty) } else { v });
                    self.push_store(value, made);
                }
                Some(made)
            }
            Expr::Object(object) => Some(self.object(object)),
            Expr::Arrow(arrow) => self.function(self.node(arrow)),
            Expr::Fn(f) => {
                let value = self.function(self.node(f.function.as_ref()));
                // Its own name is a variable around it, which its code captures.
                let own = f.ident.as_ref().and_then(|name| self.model.declared(self.file, name));
                if let (Some(value), Some(own)) = (value, own.filter(|own| self.facts.is_captured(*own))) {
                    let own = self.symbol(own);
                    self.push(Op::Flow(value, own));
                }
                value
            }
            Expr::Class(c) => {
                self.class(&c.class);
                None
            }
            Expr::Tpl(template) => self.template(expr, template),
            Expr::Await(e) => Some(self.awaited(&e.arg)),
            Expr::Yield(e) => Some(self.yielded(e)),
            Expr::Member(member) => self.member(member),
            Expr::SuperProp(property) => {
                let names: Vec<String> = self.model.super_name(self.file, &property.prop).into_iter().collect();
                Some(self.read_member(self.this, None, &names))
            }
            Expr::JSXElement(element) => Some(self.element(element)),
            Expr::JSXFragment(fragment) => {
                let made = self.site(self.node(fragment), AllocationKind::Element);
                self.children(&fragment.children, made);
                Some(made)
            }
            Expr::MetaProp(_) => Some(self.global),
            _ => self.computed(expr, join),
        }
    }

    /// The string that `template`, which is `expr`, makes; none when it has no values.
    fn template(&mut self, expr: &'p Expr, template: &'p rtc_swc::ast::Tpl) -> Option<Var> {
        let texts = self.converted(&template.exprs);
        let made = (!texts.is_empty()).then(|| self.site(self.node(expr), AllocationKind::String));
        // A template with nothing else gives the text of its only value, which may be a string made before.
        let is_alone = template.quasis.iter().all(|part| part.raw.is_empty());
        if let (Some(made), [Some(text)], true) = (made, texts.as_slice(), is_alone) {
            self.push(Op::Flow(*text, made));
        }
        made
    }

    /// The value of an operator, an assignment or a call.
    fn computed(&mut self, expr: &'p Expr, join: Join) -> Option<Var> {
        match expr {
            Expr::Bin(binary) => self.binary(expr, binary),
            Expr::Unary(unary) => {
                let value = self.expr(&unary.arg);
                if matches!(unary.op, UnaryOp::Plus | UnaryOp::Minus | UnaryOp::Tilde)
                    && let Some(value) = value
                {
                    self.convert(value, self.type_of(&unary.arg));
                }
                let big = matches!(unary.op, UnaryOp::Minus | UnaryOp::Tilde) && self.may_be_big(expr);
                big.then(|| self.site(self.node(expr), AllocationKind::Native))
            }
            Expr::Update(update) => {
                self.expr(&update.arg);
                None
            }
            Expr::Assign(assign) => self.assignment(expr, assign),
            Expr::OptChain(chain) => match chain.base.as_ref() {
                OptChainBase::Member(member) => self.member(member),
                OptChainBase::Call(call) => self.call(CallForm::Optional(call), self.node(expr), join),
            },
            Expr::Call(call) => self.call(CallForm::Call(call), self.node(expr), join),
            Expr::New(new) => self.call(CallForm::New(new), self.node(expr), join),
            Expr::TaggedTpl(tagged) => self.call(CallForm::Tagged(tagged), self.node(expr), join),
            _ => None,
        }
    }

    /// The array an array literal makes; one checked as a tuple of a fixed size is an object.
    fn array_site(&mut self, expr: &Expr) -> Var {
        let types = &self.model.program.types;
        let tuple =
            self.type_of(expr).is_some_and(|ty| matches!(types.get(ty), Type::Tuple { shape, .. } if shape.is_fixed()));
        let kind = if tuple { AllocationKind::Object } else { AllocationKind::Array };
        self.site(self.node(expr), kind)
    }

    pub fn push_store(&mut self, value: Option<Var>, object: Var) {
        if let Some(value) = value {
            self.push(Op::Store { value, object });
        }
    }

    fn name(&mut self, ident: &rtc_swc::ast::Ident) -> Option<Var> {
        match self.model.named_ident(self.file, ident) {
            crate::model::Named::Function(id) if !self.facts.has_environment(id) => {
                let var = self.var();
                self.push(Op::Function(var, id));
                Some(var)
            }
            crate::model::Named::Function(_) | crate::model::Named::Binding(_) => {
                self.model.symbol(self.file, ident).map(|s| self.symbol(s))
            }
            crate::model::Named::Class(_) => None,
            crate::model::Named::Namespace(_) | crate::model::Named::Native(_) => Some(self.global),
        }
    }

    fn object(&mut self, object: &'p ObjectLit) -> Var {
        let made = self.site(self.node(object), AllocationKind::Object);
        for prop in &object.props {
            let value = match prop {
                PropOrSpread::Spread(spread) => {
                    let value = self.expr(&spread.expr);
                    value.map(|v| self.own_values(v))
                }
                PropOrSpread::Prop(prop) => match prop.as_ref() {
                    Prop::Shorthand(name) => self.name(name),
                    Prop::KeyValue(kv) => self.expr(&kv.value),
                    Prop::Assign(assign) => self.expr(&assign.value),
                    Prop::Method(m) => self.function(self.node(m.function.as_ref())),
                    Prop::Getter(g) => self.accessor(self.node(g.function.as_ref()), made),
                    Prop::Setter(s) => self.accessor(self.node(s.function.as_ref()), made),
                },
            };
            self.push_store(value, made);
        }
        if self.model.gives_then(self.file, object) {
            // A microtask may call its `then`.
            self.push(Op::Raise(made, Level::Core, Reason::Native, true));
        }
        made
    }

    /// The function of an accessor of the literal `made`, which it holds when its code uses `this`.
    fn accessor(&mut self, node: Node, made: Var) -> Option<Var> {
        let function = self.function(node)?;
        if self.model.function_at(node).is_some_and(|id| self.facts.captures_object(id)) {
            self.push(Op::Hold(made, function));
        }
        Some(function)
    }

    /// The texts of values, whose `toString` may be a method of the program; none for one that holds no memory.
    fn converted(&mut self, exprs: &'p [Box<Expr>]) -> Vec<Option<Var>> {
        let mut texts = Vec::new();
        for expr in exprs {
            let ty = self.type_of(expr);
            let value = self.expr(expr);
            texts.push(value.map(|value| self.convert(value, ty)));
        }
        texts
    }

    /// Whether `expr` may give a `bigint`.
    fn may_be_big(&self, expr: &Expr) -> bool {
        let types = &self.model.program.types;
        let is_big = |member: &TypeId| matches!(types.get(*member), Type::BigInt | Type::BigIntLiteral(_));
        self.type_of(expr).is_some_and(|ty| types.members(ty).iter().any(is_big))
    }

    fn binary(&mut self, expr: &'p Expr, binary: &'p rtc_swc::ast::BinExpr) -> Option<Var> {
        let parts = [self.expr(&binary.left), self.expr(&binary.right)];
        if matches!(binary.op, BinaryOp::LogicalAnd | BinaryOp::LogicalOr | BinaryOp::NullishCoalescing) {
            return self.either(parts);
        }
        let ty = self.type_of(expr);
        if ty == Some(well_known::BIGINT) {
            return Some(self.site(self.node(expr), AllocationKind::Native));
        }
        let is_text = binary.op == BinaryOp::Add && self.is_reference(ty);
        // An order takes the primitive of each side.
        if !is_text && !matches!(binary.op, BinaryOp::Lt | BinaryOp::LtEq | BinaryOp::Gt | BinaryOp::GtEq) {
            return None;
        }
        for (part, side) in parts.into_iter().zip([&binary.left, &binary.right]) {
            if let Some(part) = part {
                self.convert(part, self.type_of(side));
            }
        }
        is_text.then(|| self.site(self.node(expr), AllocationKind::String))
    }

    fn assignment(&mut self, expr: &'p Expr, assign: &'p rtc_swc::ast::AssignExpr) -> Option<Var> {
        let value = self.expr(&assign.right);
        let value = match assign.op {
            AssignOp::Assign | AssignOp::AndAssign | AssignOp::OrAssign | AssignOp::NullishAssign => value,
            // Any other operator makes a new value: text or a `bigint`, or a number, which has no node.
            _ if self.is_reference(self.type_of(expr)) => {
                let big = self.type_of(expr) == Some(well_known::BIGINT);
                let kind = if big { AllocationKind::Native } else { AllocationKind::String };
                Some(self.site(self.node(expr), kind))
            }
            _ => None,
        };
        self.assign(&assign.left, value);
        value
    }

    fn awaited(&mut self, arg: &'p Expr) -> Var {
        let into = self.var();
        let Some(value) = self.expr_joined(arg, Join::Awaited) else { return into };
        let types = &self.model.program.types;
        let is_promise = |ty: TypeId| types.members(ty).iter().all(|member| types.promised(*member).is_some());
        if !self.type_of(arg).is_some_and(is_promise) {
            // It may be no promise, and then it is the value.
            self.push(Op::Flow(value, into));
        }
        self.push(Op::Load { object: value, into });
        if !matches!(peel(arg), Expr::Call(_)) {
            // A promise made before rejects with a value its task gave up to the core.
            self.push(Op::Flow(self.global, self.thrown));
        }
        into
    }

    fn member(&mut self, member: &'p rtc_swc::ast::MemberExpr) -> Option<Var> {
        if let rtc_swc::ast::MemberProp::Computed(computed) = &member.prop {
            self.expr(&computed.expr);
        }
        if let Some(named) = self.model.named(self.file, &Expr::Member(member.clone())) {
            return self.named_member(&named);
        }
        let ty = self.type_of(&member.obj);
        let object = match self.model.named(self.file, &member.obj) {
            // A static field of a class.
            Some(crate::model::Named::Class(_)) => self.global,
            _ => self.expr(&member.obj)?,
        };
        Some(self.read_member(object, ty, &self.model.member_names(self.file, &member.prop)))
    }

    fn named_member(&mut self, named: &crate::model::Named) -> Option<Var> {
        match named {
            crate::model::Named::Function(id) => {
                let var = self.var();
                self.push(Op::Function(var, *id));
                Some(var)
            }
            crate::model::Named::Class(_) => None,
            _ => Some(self.global),
        }
    }

    fn element(&mut self, element: &'p JSXElement) -> Var {
        let made = self.site(self.node(element), AllocationKind::Element);
        for attr in &element.opening.attrs {
            let value = match attr {
                JSXAttrOrSpread::SpreadElement(spread) => {
                    let value = self.expr(&spread.expr);
                    value.map(|v| self.load(v))
                }
                JSXAttrOrSpread::JSXAttr(attr) => match &attr.value {
                    Some(JSXAttrValue::JSXExprContainer(container)) => self.jsx_expr(&container.expr),
                    Some(JSXAttrValue::JSXElement(element)) => Some(self.element(element)),
                    Some(JSXAttrValue::JSXFragment(fragment)) => {
                        self.children(&fragment.children, made);
                        None
                    }
                    Some(JSXAttrValue::Str(_)) | None => None,
                },
            };
            self.push_store(value, made);
        }
        self.children(&element.children, made);
        self.component(&element.opening.name, made);
        made
    }

    fn jsx_expr(&mut self, expr: &'p JSXExpr) -> Option<Var> {
        match expr {
            JSXExpr::Expr(expr) => self.expr(expr),
            JSXExpr::JSXEmptyExpr(_) => None,
        }
    }

    fn children(&mut self, children: &'p [JSXElementChild], made: Var) {
        for child in children {
            let value = match child {
                JSXElementChild::JSXText(_) => None,
                JSXElementChild::JSXExprContainer(container) => self.jsx_expr(&container.expr),
                JSXElementChild::JSXSpreadChild(spread) => {
                    let value = self.expr(&spread.expr);
                    value.map(|v| self.load(v))
                }
                JSXElementChild::JSXElement(element) => Some(self.element(element)),
                JSXElementChild::JSXFragment(fragment) => {
                    self.children(&fragment.children, made);
                    None
                }
            };
            self.push_store(value, made);
        }
    }
}

/// Whether the head of the loop `stmt` declares its value with `using`.
fn is_using_loop(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::For(looping) => matches!(looping.init, Some(VarDeclOrExpr::UsingDecl(_))),
        Stmt::ForOf(looping) => matches!(looping.left, ForHead::UsingDecl(_)),
        _ => false,
    }
}
