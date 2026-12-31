//! The walk of a function in the order it runs, which keeps the places that are fresh (`stale.rs`).

use std::collections::{HashMap, HashSet};

use rtc_swc::ast::{
    AssignExpr, AssignOp, AssignTarget, AssignTargetPat, BinExpr, BinaryOp, CallExpr, Callee, Class, Constructor, Decl,
    Expr, ExprOrSpread, ForHead, Function, Lit, MemberExpr, MemberProp, NewExpr, ObjectPat, ObjectPatProp,
    OptChainBase, OptChainExpr, Pat, PropName, PropOrSpread, SimpleAssignTarget, Stmt, UnaryExpr, UnaryOp, UsingDecl,
    VarDecl, VarDeclOrExpr, VarDeclarator,
};
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::Type;
use rtc_types::walk::{Visit, walk_expr, walk_item, walk_jsx};

use crate::collect::instance_initializer;
use crate::devirt::Target;
use crate::model::{Body, FunctionId, Named, Node, Param, callee_member, member_name, peel};
use crate::natives;
use crate::stale::{Changes, Others, Place, Reading, World};

/// The places that are fresh where the walk is; none where nothing runs.
pub(crate) type Fresh = Option<HashSet<Place>>;

/// What is fresh after one of two ways.
pub(crate) fn meet(one: Fresh, other: Fresh) -> Fresh {
    match (one, other) {
        (Some(one), Some(other)) => Some(one.into_iter().filter(|place| other.contains(place)).collect()),
        (one, other) => one.or(other),
    }
}

pub(crate) struct Walker<'w, 'p> {
    pub world: &'w World<'w, 'p>,
    file: usize,
    function: FunctionId,
    pub fresh: Fresh,
    /// What the code that is looked at ahead of its turn changes, outermost first. Its reads are not kept.
    ahead: Vec<Changes>,
    readings: &'w mut HashMap<(usize, Span), Reading>,
}

impl<'w, 'p> Walker<'w, 'p> {
    pub fn new(
        world: &'w World<'w, 'p>,
        function: FunctionId,
        readings: &'w mut HashMap<(usize, Span), Reading>,
    ) -> Self {
        let file = world.model.functions[function].node.file;
        Self { world, file, function, fresh: Some(HashSet::new()), ahead: Vec::new(), readings }
    }

    /// Walks the whole function.
    pub fn run(&mut self) {
        let info = &self.world.model.functions[self.function];
        for param in &info.params {
            match param {
                Param::Pattern(pat) => self.declare(pat),
                Param::FieldDefault(assign) => self.expr(&assign.right),
                Param::Field(_) => {}
            }
        }
        match info.body {
            Body::Module(module) => module.body.iter().for_each(|item| self.item(item)),
            Body::Block(stmts) => self.statements(stmts),
            Body::Expr(expr) => self.expr(expr),
            Body::Class(class) => {
                for value in class.body.iter().filter_map(instance_initializer) {
                    self.expr(value);
                    // The property gets its value.
                    self.fresh = Some(HashSet::new());
                }
                for member in &class.body {
                    if let rtc_swc::ast::ClassMember::Constructor(constructor) = member {
                        constructor.body.iter().for_each(|body| self.statements(&body.stmts));
                    }
                }
            }
        }
    }

    /// Notes that code with these `changes` runs here.
    pub fn change(&mut self, changes: &Changes) {
        if let Some(ahead) = self.ahead.last_mut() {
            ahead.add(changes);
        }
        self.fresh = self.fresh.take().map(|fresh| self.left_of(fresh, changes));
    }

    /// What `changes` leave of `fresh`.
    pub fn left_of(&self, fresh: HashSet<Place>, changes: &Changes) -> HashSet<Place> {
        let is_kept = |place: &Place| !changes.reach(place, self.world.exposure(self.function, place));
        fresh.into_iter().filter(is_kept).collect()
    }

    /// What `walk` changes, wherever it goes.
    pub fn changes_of(&mut self, walk: impl FnOnce(&mut Self)) -> Changes {
        if !self.ahead.is_empty() {
            // What is around it is looked at ahead already, and takes note of all.
            return Changes::default();
        }
        let fresh = self.fresh.replace(HashSet::new());
        self.ahead.push(Changes::default());
        walk(self);
        self.fresh = fresh;
        self.ahead.pop().unwrap_or_default()
    }

    fn is_fresh(&self, place: &Place) -> bool {
        let is_kept = |fresh: &HashSet<Place>| fresh.contains(place);
        !self.world.is_computed(place) && (self.world.is_constant(place) || self.fresh.as_ref().is_some_and(is_kept))
    }

    fn keep(&mut self, place: Place) {
        if self.world.is_computed(&place) || self.world.is_constant(&place) {
            return;
        }
        // The object that holds it may be another one already.
        if place
            .holder()
            .is_none_or(|holder| self.is_fresh(&holder) || holder.root.is_none() && holder.steps.is_empty())
            && let Some(fresh) = &mut self.fresh
        {
            fresh.insert(place);
        }
    }

    /// The read at `span` of `place`; `tests` says whether the code only tests the value. One that goes to what takes
    /// any value of the place says as little of it.
    fn read(&mut self, place: Option<Place>, span: Span, tests: bool) {
        if place.as_ref().is_some_and(|place| self.world.is_computed(place)) {
            self.change(&Changes::calls());
        }
        let narrowed = self.world.model.program.narrowed_at(self.file, span);
        let reading = match &place {
            Some(place) if self.is_fresh(place) => Reading::Sure,
            _ if tests || narrowed.is_some_and(|read| read.passes) => Reading::Tested,
            _ => Reading::Asked,
        };
        let is_narrowed = narrowed.is_some();
        if is_narrowed && self.ahead.is_empty() {
            // Two reads with the same span are of code that the compiler wrote twice.
            let known = self.readings.entry((self.file, span)).or_insert(reading);
            if *known != reading {
                *known = Reading::Asked;
            }
        }
        if let Some(place) = place.filter(|_| !is_narrowed || reading != Reading::Tested) {
            self.keep(place);
        }
    }

    /// Whether `value` is the read of a narrowed place that gives what the place holds, of its narrower type or not.
    fn is_as_it_is(&self, value: &Expr) -> bool {
        let span = peel(value).span();
        self.world.model.program.narrowed_at(self.file, span).is_some_and(|read| read.passes)
            && self.readings.get(&(self.file, span)) != Some(&Reading::Sure)
    }

    /// An assignment to `target`, once its object and its key ran; `keeps` says whether the place holds a value of the
    /// type that the assignment leaves it with.
    fn write(&mut self, target: &Expr, keeps: bool) {
        let model = self.world.model;
        let mut changes = Changes::default();
        match peel(target) {
            Expr::Ident(name) => changes.names.extend(model.symbol(self.file, name)),
            Expr::Member(member) => self.written_member(member, &mut changes),
            _ => changes = Changes { any_property: true, ..Changes::calls() },
        }
        let runs_code = changes.others != Others::None;
        self.change(&changes);
        if let Some(place) = Place::of(model, self.file, target).filter(|_| keeps && !runs_code) {
            self.keep(place);
        }
    }

    fn written_member(&self, member: &MemberExpr, changes: &mut Changes) {
        let model = self.world.model;
        let names = model.member_names(self.file, &member.prop);
        if names.is_empty() {
            let key = match &member.prop {
                MemberProp::Computed(computed) => model.program.type_of(self.file, &computed.expr),
                _ => None,
            };
            let types = &model.program.types;
            let is_number = |ty| matches!(types.get(ty), Type::Number | Type::Native(_));
            changes.elements = true;
            changes.any_property = !key.is_some_and(is_number);
        }
        if names.iter().any(|name| self.world.setters.contains(name)) {
            changes.others = Others::Called;
        }
        changes.elements |= names.iter().any(|name| name == "length" || name.parse::<u32>().is_ok());
        changes.properties.extend(names);
        if let Some(place) = Place::of_member(model, self.file, member).filter(|place| place.steps.is_empty()) {
            // The variable of a module, through the object of the module.
            changes.names.extend(place.root);
        }
    }

    /// Whether no value of `expr` runs code of the program when it is turned into text or a number.
    fn is_plain(&self, expr: &Expr) -> bool {
        let types = &self.world.model.program.types;
        let is_plain = |ty| {
            matches!(
                types.get(ty),
                Type::Undefined
                    | Type::Null
                    | Type::Void
                    | Type::Boolean
                    | Type::Number
                    | Type::String
                    | Type::BigInt
                    | Type::Native(_)
                    | Type::BooleanLiteral(_)
                    | Type::NumberLiteral(_)
                    | Type::StringLiteral(_)
                    | Type::BigIntLiteral(_)
                    | Type::EnumMember { .. }
            )
        };
        let ty = self.world.model.program.type_of(self.file, expr);
        ty.is_some_and(|ty| types.members(ty).into_iter().all(is_plain))
    }

    fn converts(&mut self, exprs: &[&Expr]) {
        if !exprs.iter().all(|expr| self.is_plain(expr)) {
            self.change(&Changes::calls());
        }
    }

    /// The code that goes over the values of `expr` runs, unless it is a list or a text.
    pub fn iterates(&mut self, expr: &Expr) {
        let types = &self.world.model.program.types;
        let is_list = |ty| matches!(types.get(ty), Type::Array { .. } | Type::Tuple { .. } | Type::String);
        let ty = self.world.model.program.type_of(self.file, expr);
        if !ty.is_some_and(|ty| types.members(ty).into_iter().all(is_list)) {
            self.change(&Changes::calls());
        }
    }

    /// The member that `member` reads, once its object ran.
    fn member(&mut self, member: &MemberExpr, tests: bool) {
        self.expr(&member.obj);
        self.key(&member.prop);
        self.read(Place::of_member(self.world.model, self.file, member), member.span, tests);
        let is_named = !self.world.model.member_names(self.file, &member.prop).is_empty();
        if !is_named
            && !self.world.getters.is_empty()
            && !matches!(&member.prop, MemberProp::Computed(key) if self.is_plain(&key.expr))
        {
            self.change(&Changes::calls());
        }
    }

    fn key(&mut self, prop: &MemberProp) {
        if let MemberProp::Computed(computed) = prop {
            self.expr(&computed.expr);
        }
    }

    /// `expr` where the code only tests its value.
    pub fn tested(&mut self, expr: &Expr) {
        match expr {
            Expr::Paren(inner) => self.tested(&inner.expr),
            Expr::Ident(name) => {
                let place = self.world.model.symbol(self.file, name).map(Place::of_name);
                self.read(place, name.span, true);
            }
            Expr::Member(member) => self.member(member, true),
            _ => self.expr(expr),
        }
    }

    /// The condition `expr`: what is fresh where it is true and where it is false.
    pub fn condition(&mut self, expr: &Expr) -> (Fresh, Fresh) {
        match expr {
            Expr::Paren(inner) => return self.condition(&inner.expr),
            Expr::Lit(Lit::Bool(literal)) => {
                let here = self.fresh.clone();
                return if literal.value { (here, None) } else { (None, here) };
            }
            Expr::Unary(unary) if unary.op == UnaryOp::Bang => {
                let (yes, no) = self.condition(&unary.arg);
                return (no, yes);
            }
            Expr::Bin(bin) if bin.op == BinaryOp::LogicalAnd => {
                let (yes, no) = self.condition(&bin.left);
                self.fresh = yes;
                let (yes, other) = self.condition(&bin.right);
                return (yes, meet(no, other));
            }
            Expr::Bin(bin) if bin.op == BinaryOp::LogicalOr => {
                let (yes, no) = self.condition(&bin.left);
                self.fresh = no;
                let (other, no) = self.condition(&bin.right);
                return (meet(yes, other), no);
            }
            _ => self.tested(expr),
        }
        (self.fresh.clone(), self.fresh.clone())
    }

    fn binary(&mut self, bin: &BinExpr) {
        match bin.op {
            BinaryOp::LogicalAnd | BinaryOp::LogicalOr | BinaryOp::NullishCoalescing => {
                self.expr(&bin.left);
                self.maybe(|walker| walker.expr(&bin.right));
            }
            BinaryOp::EqEqEq | BinaryOp::NotEqEq | BinaryOp::EqEq | BinaryOp::NotEq => {
                self.tested(&bin.left);
                self.tested(&bin.right);
                if matches!(bin.op, BinaryOp::EqEq | BinaryOp::NotEq)
                    && !is_nothing(&bin.left)
                    && !is_nothing(&bin.right)
                {
                    self.converts(&[&bin.left, &bin.right]);
                }
            }
            BinaryOp::In => {
                if !matches!(&*bin.left, Expr::PrivateName(_)) {
                    self.expr(&bin.left);
                    self.converts(&[&bin.left]);
                }
                self.expr(&bin.right);
            }
            BinaryOp::InstanceOf => {
                self.expr(&bin.left);
                self.expr(&bin.right);
                if self.world.has_instance_tests {
                    self.change(&Changes::calls());
                }
            }
            _ => {
                self.expr(&bin.left);
                self.expr(&bin.right);
                self.converts(&[&bin.left, &bin.right]);
            }
        }
    }

    /// Code that may not run.
    pub fn maybe(&mut self, walk: impl FnOnce(&mut Self)) {
        let before = self.fresh.clone();
        walk(self);
        self.fresh = meet(before, self.fresh.take());
    }

    fn unary(&mut self, unary: &UnaryExpr) {
        match unary.op {
            UnaryOp::Bang | UnaryOp::TypeOf => self.tested(&unary.arg),
            UnaryOp::Minus | UnaryOp::Plus | UnaryOp::Tilde => {
                self.expr(&unary.arg);
                self.converts(&[&unary.arg]);
            }
            _ => self.expr(&unary.arg),
        }
    }

    fn assign(&mut self, assign: &AssignExpr) {
        let target = match &assign.left {
            AssignTarget::Pat(pattern) => {
                self.expr(&assign.right);
                return self.assign_pattern(pattern);
            }
            AssignTarget::Simple(target) => target,
        };
        let Some(target) = target_of(target) else {
            // The setter of the superclass.
            self.expr(&assign.right);
            return self.change(&Changes { any_property: true, ..Changes::calls() });
        };
        match assign.op {
            AssignOp::Assign => {
                self.object_and_key(&target);
                self.expr(&assign.right);
                let keeps = !self.is_as_it_is(&assign.right);
                self.write(&target, keeps);
            }
            AssignOp::AndAssign | AssignOp::OrAssign | AssignOp::NullishAssign => {
                self.expr(&target);
                self.maybe(|walker| {
                    walker.expr(&assign.right);
                    walker.write(&target, true);
                });
            }
            _ => {
                self.expr(&target);
                self.expr(&assign.right);
                self.converts(&[&target, &assign.right]);
                self.write(&target, false);
            }
        }
    }

    /// What runs of `target` before the value that is assigned to it.
    fn object_and_key(&mut self, target: &Expr) {
        if let Expr::Member(member) = peel(target) {
            self.expr(&member.obj);
            self.key(&member.prop);
        }
    }

    fn assign_pattern(&mut self, pattern: &AssignTargetPat) {
        match pattern {
            AssignTargetPat::Array(array) => {
                self.change(&Changes::calls());
                array.elems.iter().flatten().for_each(|item| self.assigned(item));
            }
            AssignTargetPat::Object(object) => self.assigned_object(object),
            AssignTargetPat::Invalid(_) => {}
        }
    }

    /// The names and the members that the pattern `pat` assigns.
    fn assigned(&mut self, pat: &Pat) {
        match pat {
            Pat::Ident(name) => self.write(&Expr::Ident(name.id.clone()), false),
            Pat::Expr(target) => {
                self.object_and_key(target);
                self.write(target, false);
            }
            Pat::Assign(assign) => {
                self.maybe(|walker| walker.expr(&assign.right));
                self.assigned(&assign.left);
            }
            Pat::Rest(rest) => self.assigned(&rest.arg),
            Pat::Array(array) => {
                self.change(&Changes::calls());
                array.elems.iter().flatten().for_each(|item| self.assigned(item));
            }
            Pat::Object(object) => self.assigned_object(object),
            Pat::Invalid(_) => {}
        }
    }

    fn assigned_object(&mut self, object: &ObjectPat) {
        // What it reads may have a getter.
        self.change(&Changes::calls());
        for prop in &object.props {
            match prop {
                ObjectPatProp::KeyValue(pair) => {
                    self.pattern_key(&pair.key);
                    self.assigned(&pair.value);
                }
                ObjectPatProp::Assign(assign) => {
                    assign.value.iter().for_each(|value| self.maybe(|walker| walker.expr(value)));
                    self.write(&Expr::Ident(assign.key.id.clone()), false);
                }
                ObjectPatProp::Rest(rest) => self.assigned(&rest.arg),
            }
        }
    }

    fn pattern_key(&mut self, key: &PropName) {
        if let PropName::Computed(computed) = key {
            self.expr(&computed.expr);
        }
    }

    /// The names that `pat` declares get their values.
    pub fn declare(&mut self, pat: &Pat) {
        match pat {
            Pat::Ident(name) => {
                let Some(symbol) = self.world.model.declared(self.file, &name.id) else { return };
                self.change(&Changes { names: HashSet::from([symbol]), ..Changes::default() });
                self.keep(Place::of_name(symbol));
            }
            Pat::Assign(assign) => {
                self.maybe(|walker| walker.expr(&assign.right));
                self.declare(&assign.left);
            }
            Pat::Rest(rest) => self.declare(&rest.arg),
            Pat::Array(array) => {
                self.change(&Changes::calls());
                array.elems.iter().flatten().for_each(|item| self.declare(item));
            }
            Pat::Object(object) => {
                self.change(&Changes::calls());
                for prop in &object.props {
                    match prop {
                        ObjectPatProp::KeyValue(pair) => {
                            self.pattern_key(&pair.key);
                            self.declare(&pair.value);
                        }
                        ObjectPatProp::Assign(assign) => {
                            assign.value.iter().for_each(|value| self.maybe(|walker| walker.expr(value)));
                            self.declare(&Pat::Ident(assign.key.clone()));
                        }
                        ObjectPatProp::Rest(rest) => self.declare(&rest.arg),
                    }
                }
            }
            Pat::Expr(_) | Pat::Invalid(_) => {}
        }
    }

    fn declarator(&mut self, declarator: &VarDeclarator) {
        declarator.init.iter().for_each(|init| self.expr(init));
        self.declare(&declarator.name);
        if let (Pat::Ident(name), Some(init)) = (&declarator.name, &declarator.init)
            && self.is_as_it_is(init)
            && let Some(symbol) = self.world.model.declared(self.file, &name.id)
        {
            self.change(&Changes { names: HashSet::from([symbol]), ..Changes::default() });
        }
    }

    pub fn variables(&mut self, var: &VarDecl) {
        var.decls.iter().for_each(|declarator| self.declarator(declarator));
    }

    pub fn using(&mut self, using: &UsingDecl) {
        using.decls.iter().for_each(|declarator| self.declarator(declarator));
    }

    /// What the head of a loop declares or assigns, for each value.
    pub fn head(&mut self, head: &ForHead) {
        match head {
            ForHead::VarDecl(var) => var.decls.iter().for_each(|declarator| self.declare(&declarator.name)),
            ForHead::UsingDecl(using) => using.decls.iter().for_each(|declarator| self.declare(&declarator.name)),
            ForHead::Pat(pat) => self.assigned(pat),
        }
    }

    pub fn first(&mut self, init: &VarDeclOrExpr) {
        match init {
            VarDeclOrExpr::VarDecl(var) => self.variables(var),
            VarDeclOrExpr::UsingDecl(using) => self.using(using),
            VarDeclOrExpr::Expr(expr) => self.expr(expr),
        }
    }

    fn arguments(&mut self, args: &[ExprOrSpread]) {
        for arg in args {
            self.expr(&arg.expr);
            if arg.spread.is_some() {
                self.iterates(&arg.expr);
            }
        }
    }

    fn call(&mut self, call: &CallExpr) {
        if let Callee::Expr(callee) = &call.callee {
            self.expr(callee);
        }
        self.arguments(&call.args);
        let callee = if let Callee::Expr(callee) = &call.callee { Some(&**callee) } else { None };
        self.runs(call.span, callee, &call.args);
    }

    fn new_object(&mut self, new: &NewExpr) {
        self.expr(&new.callee);
        let args = new.args.as_deref().unwrap_or_default();
        self.arguments(args);
        self.runs(new.span, None, args);
    }

    /// The code that the call at `span` calls runs.
    fn runs(&mut self, span: Span, callee: Option<&Expr>, args: &[ExprOrSpread]) {
        let decision = self.world.calls.targets.calls.get(&Node::new(self.file, span));
        let is_quiet = match decision.map(|decision| &decision.target) {
            Some(Target::Native) => callee.is_some_and(|callee| self.is_quiet_native(callee, args)),
            Some(Target::Value | Target::Mixed(_)) | None => false,
            Some(target) => {
                let functions = target.functions();
                !functions.is_empty() && functions.into_iter().all(|function| self.world.calls.is_quiet(function))
            }
        };
        if !is_quiet {
            self.change(&Changes::calls());
        }
    }

    /// Whether the native function `callee` leaves all as it was.
    fn is_quiet_native(&self, callee: &Expr, args: &[ExprOrSpread]) -> bool {
        if !args.iter().all(|arg| arg.spread.is_none() && self.is_plain(&arg.expr)) {
            return false;
        }
        let runs_nothing = |rule: natives::Native| rule.pure && rule.callback.is_none();
        let Some(member) = callee_member(callee) else {
            let Expr::Ident(name) = peel(callee) else { return false };
            let rule = natives::function(&name.sym);
            return runs_nothing(rule) && !natives::changes_first(rule);
        };
        let Some(name) = member_name(&member.prop) else { return false };
        if let Some(Named::Native(object)) = self.world.model.named(self.file, &member.obj) {
            return runs_nothing(natives::static_member(&object, &name));
        }
        // A text or a number runs no code of the program, and a list only to give its text.
        let is_text = matches!(&*name, "join" | "toString" | "toLocaleString" | "toJSON");
        natives::method(&name).is_some_and(|rule| {
            runs_nothing(rule) && !natives::changes_receiver(&name, rule) && (!is_text || self.is_plain(&member.obj))
        })
    }

    fn chain(&mut self, chain: &OptChainExpr) {
        match &*chain.base {
            OptChainBase::Member(member) => self.member(member, false),
            OptChainBase::Call(call) => {
                self.expr(&call.callee);
                self.maybe(|walker| {
                    walker.arguments(&call.args);
                    walker.change(&Changes::calls());
                });
            }
        }
    }

    fn object(&mut self, props: &[PropOrSpread]) {
        for prop in props {
            match prop {
                PropOrSpread::Spread(spread) => {
                    self.expr(&spread.expr);
                    // It reads each property, which may have a getter.
                    self.change(&Changes::calls());
                }
                PropOrSpread::Prop(prop) => self.property(prop),
            }
        }
    }

    fn property(&mut self, prop: &rtc_swc::ast::Prop) {
        use rtc_swc::ast::Prop;
        match prop {
            Prop::Shorthand(name) => self.expr(&Expr::Ident(name.clone())),
            Prop::KeyValue(pair) => {
                self.pattern_key(&pair.key);
                self.expr(&pair.value);
            }
            Prop::Assign(assign) => self.expr(&assign.value),
            Prop::Getter(getter) => self.pattern_key(&getter.key),
            Prop::Setter(setter) => self.pattern_key(&setter.key),
            Prop::Method(method) => self.pattern_key(&method.key),
        }
    }

    /// The expressions that stop here until something else ran.
    fn stops(&mut self, value: Option<&Expr>) {
        if let Some(value) = value {
            self.expr(value);
        }
        self.change(&Changes::waits());
    }
}

impl<'a> Visit<'a> for Walker<'_, '_> {
    fn item(&mut self, item: &'a rtc_swc::ast::ModuleItem) {
        walk_item(self, item);
    }

    fn stmt(&mut self, stmt: &'a Stmt) {
        self.statement(stmt);
    }

    fn statements(&mut self, stmts: &'a [Stmt]) {
        self.block(stmts);
    }

    fn decl(&mut self, decl: &'a Decl) {
        match decl {
            Decl::Var(var) => self.variables(var),
            Decl::Using(using) => self.using(using),
            Decl::Class(class) => self.class(&class.class),
            _ => {}
        }
    }

    fn expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Ident(name) => {
                let place = self.world.model.symbol(self.file, name).map(Place::of_name);
                self.read(place, name.span, false);
            }
            Expr::This(this) => self.read(Some(Place::this()), this.span, false),
            Expr::Member(member) => self.member(member, false),
            Expr::OptChain(chain) => self.chain(chain),
            Expr::Call(call) => self.call(call),
            Expr::New(new) => self.new_object(new),
            Expr::Assign(assign) => self.assign(assign),
            Expr::Update(update) => {
                self.expr(&update.arg);
                self.converts(&[&update.arg]);
                self.write(&update.arg, true);
            }
            Expr::Bin(bin) => self.binary(bin),
            Expr::Unary(unary) => self.unary(unary),
            Expr::Cond(cond) => {
                let (yes, no) = self.condition(&cond.test);
                self.fresh = yes;
                self.expr(&cond.cons);
                let after = std::mem::replace(&mut self.fresh, no);
                self.expr(&cond.alt);
                self.fresh = meet(after, self.fresh.take());
            }
            Expr::Object(object) => self.object(&object.props),
            Expr::Array(array) => array.elems.iter().flatten().for_each(|item| {
                self.arguments(std::slice::from_ref(item));
            }),
            Expr::Tpl(template) => {
                for value in &template.exprs {
                    self.expr(value);
                    self.converts(&[value]);
                }
            }
            Expr::Await(wait) => self.stops(Some(&wait.arg)),
            Expr::Yield(yielded) => self.stops(yielded.arg.as_deref()),
            Expr::Arrow(_) | Expr::Fn(_) => {}
            Expr::Class(class) => self.class(&class.class),
            Expr::SuperProp(_) | Expr::TaggedTpl(_) => {
                walk_expr(self, expr);
                self.change(&Changes::calls());
            }
            _ => walk_expr(self, expr),
        }
    }

    fn pat(&mut self, pat: &'a Pat) {
        self.declare(pat);
    }

    fn function(&mut self, _: &'a Function) {}

    fn constructor(&mut self, _: &'a Constructor) {}

    /// The statics of a class run here, with another `this`. Their reads ask the values.
    fn class(&mut self, class: &'a Class) {
        class.super_class.iter().for_each(|base| self.expr(base));
        self.change(&Changes::waits());
        self.fresh = self.fresh.take().map(|_| HashSet::new());
        if let Some(ahead) = self.ahead.last_mut() {
            // They may assign any variable of the function.
            ahead.any_property = true;
            ahead.names.extend(self.world.model.uses[self.function].names.iter().map(|(name, _)| *name));
        }
    }

    fn jsx(&mut self, element: &'a rtc_swc::ast::JSXElement) {
        walk_jsx(self, element);
        self.change(&Changes::calls());
    }

    fn ts_type(&mut self, _: &'a rtc_swc::ast::TsType) {}
}

/// Whether `expr` is `null` or `undefined`, with which nothing is converted to be compared.
fn is_nothing(expr: &Expr) -> bool {
    match peel(expr) {
        Expr::Lit(Lit::Null(_)) => true,
        Expr::Ident(name) => &*name.sym == "undefined",
        _ => false,
    }
}

/// The target of an assignment as the expression that reads it; none for a member of the superclass.
fn target_of(target: &SimpleAssignTarget) -> Option<Expr> {
    Some(match target {
        SimpleAssignTarget::Ident(name) => Expr::Ident(name.id.clone()),
        SimpleAssignTarget::Member(member) => Expr::Member(member.clone()),
        SimpleAssignTarget::Paren(inner) => (*inner.expr).clone(),
        SimpleAssignTarget::TsAs(inner) => (*inner.expr).clone(),
        SimpleAssignTarget::TsNonNull(inner) => (*inner.expr).clone(),
        SimpleAssignTarget::TsSatisfies(inner) => (*inner.expr).clone(),
        SimpleAssignTarget::TsTypeAssertion(inner) => (*inner.expr).clone(),
        _ => return None,
    })
}
