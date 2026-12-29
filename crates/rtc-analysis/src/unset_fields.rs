//! The fields that the program may read before they have a value (008 FR-015). TypeScript sees that a constructor gives
//! a value to each field, except for one written `x!: T`, and not who reads it before. A method that the constructor
//! calls may, and so may anyone it gives `this` to, and the constructor of a superclass that calls an overridden method.
//!
//! The pass follows the construction of an object of each class in the order the code runs, with the fields that have a
//! value for sure at each point, through the methods called on `this`.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use rtc_swc::ast::{
    ArrowExpr, ArrowFunctionBody, AssignExpr, AssignOp, AssignTarget, BinaryOp, CallExpr, Callee, Class, ClassMember,
    Expr, Function, IfStmt, MemberExpr, SimpleAssignTarget, Stmt, TryStmt,
};
use rtc_types::walk::{Visit, walk_expr, walk_stmt};

use crate::collect::{constructor_param, field_name, instance_initializer};
use crate::model::{Body, ClassId, FunctionId, FunctionKind, Model, Named, Param, peel};
use crate::shapes::{initialized_field, own_field_names};

/// The native function that the constructor of `Error` gives the new object to.
const CAPTURE: &str = "captureStack";

/// Fields, by the class of the ancestry that gives them their place and their name.
pub type Fields = BTreeSet<(ClassId, String)>;

/// The fields of the objects of the classes `made` that may be read without a value.
#[must_use]
pub fn unset_fields(model: &Model<'_>, made: impl IntoIterator<Item = ClassId>) -> Fields {
    let mut found = Fields::new();
    for class in made {
        let mut walk = Walk::new(model, class);
        walk.construct(class);
        // One that no constructor gives a value for sure.
        walk.escape();
        found.append(&mut walk.found);
    }
    found
}

/// The names of the fields that have a value for sure; none where the code cannot be reached.
type Assigned = Option<BTreeSet<String>>;

/// What a call does with the object, by its function and the fields that had a value before.
type Seen = HashMap<(FunctionId, BTreeSet<String>), Assigned>;

struct Walk<'m, 'p> {
    model: &'m Model<'p>,
    /// The class of the object.
    class: ClassId,
    /// Each field with the class that gives it its place.
    fields: BTreeMap<String, ClassId>,
    /// The class whose code this is, and its file.
    home: ClassId,
    file: usize,
    assigned: Assigned,
    /// The state at each `return` of the function.
    returns: Vec<BTreeSet<String>>,
    /// The arrow functions held in a field, which run when something reads it.
    held: BTreeMap<String, &'p ArrowExpr>,
    seen: Seen,
    found: Fields,
}

/// The fields that both ways of a branch give a value.
fn both(a: Assigned, b: Assigned) -> Assigned {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.intersection(&b).cloned().collect()),
        (a, b) => a.or(b),
    }
}

impl<'m, 'p> Walk<'m, 'p> {
    fn new(model: &'m Model<'p>, class: ClassId) -> Self {
        // An optional field is read as one without a value from the start.
        let (mut fields, mut optional) = (BTreeMap::new(), BTreeSet::new());
        for ancestor in model.ancestry(class).into_iter().rev() {
            for (name, is_optional) in own_field_names(model, ancestor) {
                if is_optional {
                    optional.insert(name.clone());
                }
                fields.entry(name).or_insert(ancestor);
            }
        }
        Self {
            model,
            class,
            fields,
            home: class,
            file: model.program.classes[class].file,
            assigned: Some(optional),
            returns: Vec::new(),
            held: BTreeMap::new(),
            seen: Seen::new(),
            found: Fields::new(),
        }
    }

    /// Runs `code` as the body of a function of `home`. Its `return` ends it, not the function around it.
    fn within(&mut self, home: ClassId, code: impl FnOnce(&mut Self)) {
        let file = self.model.program.classes[home].file;
        let outer = (self.home, self.file, std::mem::take(&mut self.returns));
        (self.home, self.file) = (home, file);
        code(self);
        let returns = std::mem::take(&mut self.returns);
        self.assigned = returns.into_iter().fold(self.assigned.take(), |all, one| both(all, Some(one)));
        (self.home, self.file, self.returns) = outer;
    }

    /// The constructor of `class` on the object.
    fn construct(&mut self, class: ClassId) {
        let Some(ast) = self.model.classes[class].as_ref().map(|info| info.ast) else { return };
        self.within(class, |walk| {
            let base = walk.model.program.classes[class].base;
            let written = ast.body.iter().find_map(|member| match member {
                ClassMember::Constructor(c) if c.body.is_some() => Some(c),
                _ => None,
            });
            let Some(written) = written else {
                walk.superclass(ast);
                return;
            };
            for param in &written.params {
                match constructor_param(param) {
                    Param::Pattern(pat) => walk.pat(pat),
                    Param::FieldDefault(assign) => walk.expr(&assign.right),
                    Param::Field(_) => {}
                }
            }
            if base.is_none() {
                walk.initialize(ast);
            }
            written.body.iter().flat_map(|body| &body.stmts).for_each(|stmt| walk.stmt(stmt));
        });
    }

    /// `super(…)` in `ast`, after which its fields get their values.
    fn superclass(&mut self, ast: &'p Class) {
        if let Some(base) = self.model.program.classes[self.home].base {
            self.construct(base);
        }
        self.initialize(ast);
    }

    fn initialize(&mut self, ast: &'p Class) {
        for member in &ast.body {
            let Some(value) = instance_initializer(member) else { continue };
            let name = initialized_field(self.model, self.file, member);
            self.put(name, value);
        }
        let params = ast.body.iter().filter_map(|member| match member {
            ClassMember::Constructor(c) if c.body.is_some() => Some(&c.params),
            _ => None,
        });
        for param in params.flatten().map(constructor_param) {
            self.assign(field_name(&param).map(|binding| binding.id.sym.to_string()));
        }
    }

    /// Gives the field `name` the value `value`.
    fn put(&mut self, name: Option<String>, value: &'p Expr) {
        match (peel(value), &name) {
            (Expr::Arrow(arrow), Some(name)) => _ = self.held.insert(name.clone(), arrow),
            (value, _) => self.expr(value),
        }
        self.assign(name);
    }

    fn assign(&mut self, name: Option<String>) {
        if let (Some(assigned), Some(name)) = (&mut self.assigned, name) {
            assigned.insert(name);
        }
    }

    /// Anyone may read any field from here on.
    fn escape(&mut self) {
        let Some(assigned) = &self.assigned else { return };
        let unset = self.fields.iter().filter(|(name, _)| !assigned.contains(*name));
        self.found.extend(unset.map(|(name, class)| (*class, name.clone())));
    }

    /// A use of the member `name` of the object other than an assignment.
    fn read(&mut self, name: &str, kind: FunctionKind) {
        let Some(assigned) = &self.assigned else { return };
        if let Some(class) = self.fields.get(name) {
            if !assigned.contains(name) {
                self.found.insert((*class, name.to_owned()));
            }
            // It may run now, and the arrow function sees the object as it is.
            if let Some(arrow) = self.held.remove(name) {
                self.arrow(arrow);
                self.held.insert(name.to_owned(), arrow);
            }
            return;
        }
        let from = if name.starts_with('#') { self.home } else { self.class };
        self.member(from, name, kind);
    }

    /// Runs the method or the accessor `name` that `from` has.
    fn member(&mut self, from: ClassId, name: &str, kind: FunctionKind) {
        match self.model.method(from, name, kind, false).and_then(|method| method.function) {
            Some(function) => self.call(function),
            // An accessor without the other half does nothing with the object, and an unknown member may do anything.
            None if self.is_accessor(from, name) => {}
            None => self.escape(),
        }
    }

    fn is_accessor(&self, class: ClassId, name: &str) -> bool {
        let has = |kind| self.model.method(class, name, kind, false).is_some();
        has(FunctionKind::Getter) || has(FunctionKind::Setter)
    }

    /// The kind of the member `name` when something reads it.
    fn kind_of(&self, name: &str) -> FunctionKind {
        let from = if name.starts_with('#') { self.home } else { self.class };
        if self.is_accessor(from, name) { FunctionKind::Getter } else { FunctionKind::Method }
    }

    fn call(&mut self, function: FunctionId) {
        let Some(before) = self.assigned.clone() else { return };
        let info = &self.model.functions[function];
        let key = (function, before.clone());
        if let Some(after) = self.seen.get(&key) {
            self.assigned = after.clone();
            return;
        }
        // A call inside its own run reads nothing that the outer one does not.
        self.seen.insert(key.clone(), Some(before.clone()));
        let home = info.class.unwrap_or(self.home);
        self.within(home, |walk| {
            for param in &info.params {
                if let Param::Pattern(pat) = param {
                    walk.pat(pat);
                }
            }
            match info.body {
                Body::Block(stmts) => stmts.iter().for_each(|stmt| walk.stmt(stmt)),
                Body::Expr(value) => walk.expr(value),
                Body::Module(_) | Body::Class(_) => {}
            }
        });
        if info.is_async || info.is_generator {
            // What follows a wait runs later, with no fewer fields.
            self.assigned = Some(before);
        }
        self.seen.insert(key, self.assigned.clone());
    }

    /// The code of a function that may run now or later, or never.
    fn arrow(&mut self, arrow: &'p ArrowExpr) {
        self.maybe(|walk| {
            walk.within(walk.home, |walk| {
                arrow.params.iter().for_each(|param| walk.pat(param));
                match arrow.body.as_ref() {
                    ArrowFunctionBody::FunctionBody(block) => block.stmts.iter().for_each(|stmt| walk.stmt(stmt)),
                    ArrowFunctionBody::Expr(value) => walk.expr(value),
                }
            });
        });
    }

    /// Code that may not run: what it assigns does not count after it.
    fn maybe(&mut self, code: impl FnOnce(&mut Self)) {
        let before = self.assigned.clone();
        code(self);
        self.assigned = before;
    }

    /// One of two pieces of code.
    fn either(&mut self, one: impl FnOnce(&mut Self), other: impl FnOnce(&mut Self)) {
        let before = self.assigned.clone();
        one(self);
        let after = std::mem::replace(&mut self.assigned, before);
        other(self);
        self.assigned = both(after, self.assigned.take());
    }

    /// The name of the member that `member` takes from the object; none when it is of another value.
    fn own_name(&self, member: &MemberExpr) -> Option<String> {
        if !matches!(peel(&member.obj), Expr::This(_)) {
            return None;
        }
        let mut names = self.model.member_names(self.file, &member.prop).into_iter();
        names.next().filter(|_| names.next().is_none())
    }

    fn assignment(&mut self, assign: &'p AssignExpr) {
        let name = match &assign.left {
            AssignTarget::Simple(SimpleAssignTarget::Member(member)) => self.own_name(member),
            _ => None,
        };
        let Some(name) = name else {
            let AssignExpr { left, right, .. } = assign;
            if let AssignTarget::Simple(SimpleAssignTarget::Member(member)) = left {
                self.member_parts(member);
            } else {
                rtc_types::walk::assign_target(self, left);
            }
            self.expr(right);
            return;
        };
        let is_field = self.fields.contains_key(&name);
        if assign.op != AssignOp::Assign {
            self.read(&name, self.kind_of(&name));
            self.maybe(|walk| walk.expr(&assign.right));
        } else if is_field {
            self.put(Some(name), &assign.right);
            return;
        } else {
            self.expr(&assign.right);
        }
        if !is_field {
            self.read(&name, FunctionKind::Setter);
        }
    }

    fn member_parts(&mut self, member: &'p MemberExpr) {
        self.expr(&member.obj);
        if let rtc_swc::ast::MemberProp::Computed(computed) = &member.prop {
            self.expr(&computed.expr);
        }
    }

    fn call_expr(&mut self, call: &'p CallExpr) {
        // The arguments are ready when the function runs.
        let arguments = |walk: &mut Self| call.args.iter().for_each(|argument| walk.expr(&argument.expr));
        match &call.callee {
            Callee::Super(_) => {
                arguments(self);
                if let Some(info) = &self.model.classes[self.home] {
                    self.superclass(info.ast);
                }
            }
            // It walks the frames of the stack and reads no field.
            Callee::Expr(callee) if self.is_capture(callee) => {}
            Callee::Expr(callee) => {
                arguments(self);
                self.expr(callee);
            }
            Callee::Import(_) => arguments(self),
        }
    }

    /// Whether `callee` is the function of the runtime that gives an error its trace.
    fn is_capture(&self, callee: &Expr) -> bool {
        matches!(self.model.named(self.file, callee), Some(Named::Native(name)) if name == CAPTURE)
    }

    fn branch(&mut self, branch: &'p IfStmt) {
        self.expr(&branch.test);
        self.either(|walk| walk.stmt(&branch.cons), |walk| branch.alt.iter().for_each(|alt| walk.stmt(alt)));
    }

    fn attempt(&mut self, attempt: &'p TryStmt) {
        let before = self.assigned.clone();
        let block = |walk: &mut Self| attempt.block.stmts.iter().for_each(|stmt| walk.stmt(stmt));
        match &attempt.handler {
            Some(handler) => self.either(block, |walk| {
                handler.param.iter().for_each(|param| walk.pat(param));
                handler.body.stmts.iter().for_each(|stmt| walk.stmt(stmt));
            }),
            None => block(self),
        }
        let Some(finalizer) = &attempt.finalizer else { return };
        // It also runs when the block throws at its start.
        let after = std::mem::replace(&mut self.assigned, before);
        finalizer.stmts.iter().for_each(|stmt| self.stmt(stmt));
        self.assigned = match (after, self.assigned.take()) {
            (Some(after), Some(last)) => Some(after.union(&last).cloned().collect()),
            _ => None,
        };
    }
}

impl<'p> Visit<'p> for Walk<'_, 'p> {
    fn stmt(&mut self, stmt: &'p Stmt) {
        match stmt {
            Stmt::Return(done) => {
                done.arg.iter().for_each(|value| self.expr(value));
                self.returns.extend(self.assigned.take());
            }
            Stmt::Throw(throw) => {
                self.expr(&throw.arg);
                self.assigned = None;
            }
            // What follows does not run; the statement they leave counts nothing assigned in it.
            Stmt::Break(_) | Stmt::Continue(_) => self.assigned = None,
            Stmt::If(branch) => self.branch(branch),
            Stmt::Try(attempt) => self.attempt(attempt),
            Stmt::Labeled(_)
            | Stmt::Switch(_)
            | Stmt::While(_)
            | Stmt::DoWhile(_)
            | Stmt::For(_)
            | Stmt::ForIn(_)
            | Stmt::ForOf(_) => self.maybe(|walk| walk_stmt(walk, stmt)),
            _ => walk_stmt(self, stmt),
        }
    }

    fn expr(&mut self, expr: &'p Expr) {
        match expr {
            Expr::This(_) => self.escape(),
            Expr::Assign(assign) => self.assignment(assign),
            Expr::Call(call) => self.call_expr(call),
            Expr::Arrow(arrow) => self.arrow(arrow),
            Expr::Member(member) => match self.own_name(member) {
                Some(name) => self.read(&name, self.kind_of(&name)),
                None => self.member_parts(member),
            },
            Expr::SuperProp(prop) => {
                let base = self.model.program.classes[self.home].base;
                match (base, self.model.super_name(self.file, &prop.prop)) {
                    (Some(base), Some(name)) => {
                        let kind =
                            if self.is_accessor(base, &name) { FunctionKind::Getter } else { FunctionKind::Method };
                        self.member(base, &name, kind);
                    }
                    _ => self.escape(),
                }
            }
            Expr::Cond(cond) => {
                self.expr(&cond.test);
                self.either(|walk| walk.expr(&cond.cons), |walk| walk.expr(&cond.alt));
            }
            Expr::Bin(bin)
                if matches!(bin.op, BinaryOp::LogicalAnd | BinaryOp::LogicalOr | BinaryOp::NullishCoalescing) =>
            {
                self.expr(&bin.left);
                self.maybe(|walk| walk.expr(&bin.right));
            }
            _ => walk_expr(self, expr),
        }
    }

    /// Another function has another `this`.
    fn function(&mut self, _function: &'p Function) {}

    fn class(&mut self, _class: &'p Class) {}
}
