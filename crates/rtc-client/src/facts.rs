//! What the types say of the code of a module that JavaScript needs to know: the numbers that each operator works on, and
//! the places where a number becomes an integer of 64 bits, which is a `bigint` in the browser.
//!
//! The nodes are read before any of them changes, since the typed tree finds the type of a node by its place.

use std::collections::{HashMap, HashSet};
use std::mem::Discriminant;

use rtc_swc::ast::{
    ArrowFunctionBody, AssignExpr, AssignOp, AssignTarget, BinaryOp, CallExpr, Callee, Class, ClassMember, CondExpr,
    Constructor, Decl, Expr, ExprOrSpread, Function, Ident, JSXAttrOrSpread, JSXAttrValue, JSXElement, JSXElementName,
    JSXExpr, MemberExpr, MemberProp, NewExpr, ObjectLit, ObjectPatProp, Pat, Prop, PropName, PropOrSpread,
    SimpleAssignTarget, Stmt, UnaryExpr, UnaryOp, UpdateExpr,
};
use rtc_swc::common::{Span, Spanned};
use rtc_syntax::walk::{
    Visit, walk_class, walk_constructor, walk_decl, walk_expr, walk_function, walk_jsx, walk_module, walk_pat,
    walk_stmt,
};
use rtc_types::intern::{Interner, Signature, Type, TypeId};
use rtc_types::ir::Program;
use rtc_types::numeric::{Literal, Native, literal_of, number_of};

use crate::emit::UI;
use crate::{props, tree};

/// The numbers that a value may be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Numeric {
    /// A `number`, or a literal of one.
    Number,
    /// A native type.
    Native(Native),
}

impl Numeric {
    /// Whether it is a `bigint` in the browser.
    pub fn is_long(self) -> bool {
        matches!(self, Self::Native(Native::I64 | Native::U64))
    }
}

/// The values that an operator works on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Operands {
    pub left: Option<Numeric>,
    pub right: Option<Numeric>,
}

/// An expression: its place and its kind, since a node and its only child may share a place.
pub(crate) type Node = (Span, Discriminant<Expr>);

pub(crate) fn node(expr: &Expr) -> Node {
    (expr.span(), std::mem::discriminant(expr))
}

/// What the types say of a module.
#[derive(Debug, Default)]
pub(crate) struct Facts {
    /// The operands of each operator, assignments included, by its place.
    pub operands: HashMap<Span, Operands>,
    /// The numbers that become integers of 64 bits, and whether each is sure to be a number: an `i32 | null` is not.
    pub widened: HashMap<Node, bool>,
    /// The names whose integers are of 64 bits, where the type that a test leaves is one of a `number`.
    pub shortened: HashSet<Node>,
    /// The comparisons whose sides may be numbers of two representations, known only when they run.
    pub mixed: HashSet<Span>,
    /// Each `typeof` of what may be an integer of 64 bits.
    pub kinds: HashSet<Span>,
    /// The names of the properties of each object that an element takes its attributes from.
    pub spreads: HashMap<Span, Vec<String>>,
    /// The value of each literal that is written in another way in the browser.
    pub literals: HashMap<Node, Constant>,
    /// What the calls that ask for the address of the page get, by their places: the fields of their type.
    pub addresses: HashMap<Span, Vec<Expr>>,
    /// The integer type of each operation of `rt:num` that the module names, none when only its caller knows it.
    pub integers: HashMap<Node, Option<Native>>,
}

/// The value of a literal of a native type.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Constant {
    /// An integer of 64 bits.
    Long(i128),
    /// An `f32`, as the program wrote it: the browser finds the nearest one.
    Single(f64),
}

/// Reads the module of `file`. `types` are those of `program`, where the reader expands the ones that it needs.
pub(crate) fn read(program: &Program, types: &mut Interner, file: usize) -> Facts {
    let Some(module) = program.module(file) else { return Facts::default() };
    let declared = program.symbols.iter().filter(|symbol| symbol.file == file).map(|symbol| (symbol.decl, symbol.ty));
    let mut reader = Reader {
        program,
        types,
        file,
        declared: declared.collect(),
        results: HashMap::new(),
        returns: Vec::new(),
        bases: Vec::new(),
        updated: HashSet::new(),
        facts: Facts::default(),
    };
    walk_module(&mut reader, &module.ast);
    reader.facts
}

/// The functions of `rt:ui` that give a part of the address of the page as a type of the program.
const ADDRESSES: [&str; 2] = ["useParams", "useSearchParams"];

/// Whether `call` is one of a function of `rt:ui` with one of these names.
pub(crate) fn is_of_ui(program: &Program, file: usize, call: &CallExpr, names: &[&str]) -> bool {
    let Callee::Expr(callee) = &call.callee else { return false };
    let Expr::Ident(name) = callee.as_ref() else { return false };
    let Some(symbol) = program.symbol_of(file, name) else { return false };
    let of = &program.symbols[program.target_of(symbol)];
    names.contains(&of.name.as_str()) && program.module(of.file).is_some_and(|module| module.name.starts_with(UI))
}

/// The operations of `rt:num` whose results depend on the type of their integers are all of this module but one.
const OPERATIONS: &str = "rt:num/ops.ts";
const OF_ANY_TYPE: &str = "clamp";

/// Whether `expr` names one of the operations of `rt:num` that need the type of their integers.
fn is_operation(program: &Program, file: usize, expr: &Expr) -> bool {
    let symbol = match expr {
        Expr::Ident(name) => program.symbol_of(file, name),
        // `num.idiv`, where `num` is the whole module.
        Expr::Member(MemberExpr { obj, prop: MemberProp::Ident(member), .. }) => match obj.as_ref() {
            Expr::Ident(space) => program
                .symbol_of(file, space)
                .and_then(|space| program.symbols[program.target_of(space)].namespace)
                .and_then(|module| program.module(module))
                .and_then(|module| module.export_symbols.iter().find(|(name, _)| *name == *member.sym))
                .map(|(_, symbol)| *symbol),
            _ => None,
        },
        _ => None,
    };
    let Some(of) = symbol.map(|symbol| &program.symbols[program.target_of(symbol)]) else { return false };
    of.name != OF_ANY_TYPE && program.module(of.file).is_some_and(|module| module.name == OPERATIONS)
}

struct Reader<'p> {
    program: &'p Program,
    types: &'p mut Interner,
    file: usize,
    /// The type of each name that the module declares, by its place.
    declared: HashMap<Span, TypeId>,
    /// What each method gives, by the place of its function.
    results: HashMap<Span, TypeId>,
    /// What the functions around give, the innermost one last.
    returns: Vec<Option<TypeId>>,
    /// The signature of the constructor of the base of each class around.
    bases: Vec<Option<Signature>>,
    /// The names that `++` and `--` change, which stay names.
    updated: HashSet<Node>,
    facts: Facts,
}

impl<'a> Visit<'a> for Reader<'_> {
    fn stmt(&mut self, stmt: &'a Stmt) {
        if let Stmt::Return(ret) = stmt
            && let (Some(arg), Some(Some(ty))) = (&ret.arg, self.returns.last().copied())
        {
            self.give(arg, ty);
        }
        if let Stmt::Switch(switch) = stmt
            && let Some(ty) = self.type_of(&switch.discriminant)
        {
            switch.cases.iter().filter_map(|case| case.test.as_ref()).for_each(|test| self.give(test, ty));
        }
        walk_stmt(self, stmt);
    }

    fn decl(&mut self, decl: &'a Decl) {
        match decl {
            Decl::Fn(function) => {
                let ty = self.program.implementation_at(self.file, function.function.span);
                let ty = ty.or_else(|| self.declared.get(&function.ident.span).copied());
                self.note_result(function.function.span, ty);
            }
            Decl::Var(var) => {
                for declarator in &var.decls {
                    if let (Pat::Ident(name), Some(init)) = (&declarator.name, &declarator.init) {
                        self.give_name(&name.id, init);
                    }
                }
            }
            _ => {}
        }
        walk_decl(self, decl);
    }

    fn pat(&mut self, pat: &'a Pat) {
        match pat {
            Pat::Assign(assign) => {
                if let Pat::Ident(name) = assign.left.as_ref() {
                    self.give_name(&name.id, &assign.right);
                }
            }
            Pat::Object(object) => {
                for prop in &object.props {
                    if let ObjectPatProp::Assign(assign) = prop
                        && let Some(value) = &assign.value
                    {
                        self.give_name(&assign.key.id, value);
                    }
                }
            }
            _ => {}
        }
        walk_pat(self, pat);
    }

    fn function(&mut self, function: &'a Function) {
        let given = self.results.remove(&function.span);
        self.enter(given, function.is_async, function.is_generator);
        walk_function(self, function);
        self.returns.pop();
    }

    fn class(&mut self, class: &'a Class) {
        self.members(class);
        let base = class.super_class.as_ref().and_then(|base| self.construct(base));
        self.bases.push(base);
        walk_class(self, class);
        self.bases.pop();
    }

    fn constructor(&mut self, constructor: &'a Constructor) {
        self.returns.push(None);
        walk_constructor(self, constructor);
        self.returns.pop();
    }

    fn jsx(&mut self, element: &'a JSXElement) {
        self.props(element);
        for attr in &element.opening.attrs {
            let JSXAttrOrSpread::SpreadElement(spread) = attr else { continue };
            let properties = self.type_of(&spread.expr).and_then(|ty| self.types.object_properties(ty));
            let names = properties.unwrap_or_default().into_iter().map(|property| property.name).collect();
            self.facts.spreads.insert(spread.expr.span(), names);
        }
        walk_jsx(self, element);
    }

    fn expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Arrow(arrow) => {
                let given = self.type_of(expr).and_then(|ty| self.result(ty));
                self.enter(given, arrow.is_async, arrow.is_generator);
                if let (ArrowFunctionBody::Expr(body), Some(Some(ty))) = (arrow.body.as_ref(), self.returns.last()) {
                    self.give(body, *ty);
                }
                walk_expr(self, expr);
                self.returns.pop();
                return;
            }
            Expr::Fn(function) => {
                let ty = self.type_of(expr);
                self.note_result(function.function.span, ty);
            }
            Expr::Lit(_) => self.literal(expr),
            Expr::Cond(CondExpr { cons, alt, .. }) => self.join(expr, &[cons, alt]),
            Expr::Bin(binary) => self.binary(expr, binary.op, &binary.left, &binary.right),
            Expr::Unary(unary) => self.unary(expr, unary),
            Expr::Update(update) => self.update(update),
            Expr::Assign(assign) => self.assignment(assign),
            Expr::Call(call) => {
                self.address(expr, call);
                self.call(call);
            }
            Expr::New(new) => self.new_object(new),
            Expr::Object(object) => self.shorthands(object),
            Expr::TsInstantiation(_) | Expr::Ident(_) | Expr::Member(_) => self.operation(expr, expr.span()),
            Expr::TsAs(as_type) => {
                if let Some(ty) = self.type_of(expr) {
                    self.give(&as_type.expr, ty);
                }
            }
            Expr::TsSatisfies(satisfies) => {
                if let Some(ty) = self.type_of(expr) {
                    self.give(&satisfies.expr, ty);
                }
            }
            _ => {}
        }
        self.shorten(expr);
        walk_expr(self, expr);
    }
}

impl Reader<'_> {
    fn type_of(&self, expr: &Expr) -> Option<TypeId> {
        self.program.type_of(self.file, expr)
    }

    /// What a call that reads the address of the page takes: how the texts there become the type that it gives.
    fn address(&mut self, expr: &Expr, call: &CallExpr) {
        if is_of_ui(self.program, self.file, call, &ADDRESSES)
            && let Some(ty) = self.type_of(expr).and_then(|ty| self.result(ty))
        {
            let (kinds, read) = props::fields(self.program, self.types, ty);
            self.facts.addresses.insert(call.span, vec![kinds, read.unwrap_or_else(tree::null)]);
        }
    }

    /// The numbers among the values of `ty`.
    fn numbers(&self, ty: TypeId) -> Option<Numeric> {
        let mut found = None;
        for member in self.types.members(ty) {
            let one = match self.types.get(member) {
                Type::Native(native) => Numeric::Native(*native),
                Type::Number | Type::NumberLiteral(_) => Numeric::Number,
                Type::EnumMember { value, .. } if !self.types.get(*value).is_text() => Numeric::Number,
                _ => continue,
            };
            // An integer of 64 bits needs the most care, and a native type more than a `number`.
            let is_first = found.is_none_or(|known: Numeric| one.is_long() || known == Numeric::Number);
            if is_first && !found.is_some_and(Numeric::is_long) {
                found = Some(one);
            }
        }
        found
    }

    fn numeric(&self, expr: &Expr) -> Option<Numeric> {
        self.numbers(self.type_of(expr)?)
    }

    fn literal(&mut self, expr: &Expr) {
        let (Some(literal), Some(Numeric::Native(native))) = (literal_of(expr), self.numeric(expr)) else { return };
        let constant = match (native, literal) {
            (Native::I64 | Native::U64, Literal::Integer(value)) => Constant::Long(value),
            (Native::F32, _) => Constant::Single(number_of(expr).unwrap_or_default()),
            _ => return,
        };
        self.facts.literals.insert(node(expr), constant);
    }

    /// Notes the numbers in `expr` that become integers of 64 bits where a value of type `target` is kept.
    fn give(&mut self, expr: &Expr, target: TypeId) {
        match expr {
            Expr::Paren(paren) => self.give(&paren.expr, target),
            Expr::Cond(cond) => {
                self.give(&cond.cons, target);
                self.give(&cond.alt, target);
            }
            Expr::Seq(sequence) => {
                if let Some(last) = sequence.exprs.last() {
                    self.give(last, target);
                }
            }
            Expr::Bin(binary) if is_choice(binary.op) => {
                if binary.op != BinaryOp::LogicalAnd {
                    self.give(&binary.left, target);
                }
                self.give(&binary.right, target);
            }
            Expr::Object(object) => {
                for prop in &object.props {
                    self.give_property(prop, target);
                }
            }
            Expr::Array(array) => {
                for (at, element) in array.elems.iter().enumerate() {
                    let (Some(element), Some(ty)) = (element, self.element(target, at)) else { continue };
                    if element.spread.is_none() {
                        self.give(&element.expr, ty);
                    }
                }
            }
            _ => {
                if let Some(from) = self.type_of(expr).filter(|from| self.is_widened(*from, target)) {
                    let is_number = |one| self.numbers(one).is_some();
                    let is_sure = self.types.members(from).into_iter().all(is_number);
                    self.facts.widened.insert(node(expr), is_sure);
                }
            }
        }
    }

    /// The type of the integers of 64 bits that `expr`, a variable or a property, is declared with.
    fn long_of(&mut self, expr: &Expr) -> Option<Numeric> {
        let ty = match expr {
            Expr::Paren(paren) => return self.long_of(&paren.expr),
            Expr::Ident(name) => {
                let symbol = self.program.symbol_of(self.file, name)?;
                self.program.symbols[self.program.target_of(symbol)].ty
            }
            Expr::Member(member) => {
                let object = self.type_of(&member.obj)?;
                match &member.prop {
                    MemberProp::Ident(name) => self.property(object, &name.sym)?,
                    MemberProp::PrivateName(name) => self.property(object, &format!("#{}", name.name))?,
                    MemberProp::Computed(_) => return None,
                }
            }
            _ => return None,
        };
        self.numbers(ty).filter(|of| of.is_long())
    }

    /// Notes `expr` when its value is a `bigint` and its type one of a `number`: after `kind === 0`, the type of an `i64`
    /// is that of the literal.
    fn shorten(&mut self, expr: &Expr) {
        if !matches!(expr, Expr::Ident(_) | Expr::Member(_)) || self.updated.contains(&node(expr)) {
            return;
        }
        if self.numeric(expr).is_some_and(|of| !of.is_long()) && self.long_of(expr).is_some() {
            self.facts.shortened.insert(node(expr));
        }
    }

    /// The names of `object` that are its properties and their values.
    fn shorthands(&mut self, object: &ObjectLit) {
        for prop in &object.props {
            if let PropOrSpread::Prop(prop) = prop
                && let Prop::Shorthand(name) = prop.as_ref()
            {
                self.shorten(&Expr::Ident(name.clone()));
            }
        }
    }

    fn give_property(&mut self, prop: &PropOrSpread, target: TypeId) {
        let PropOrSpread::Prop(prop) = prop else { return };
        match prop.as_ref() {
            Prop::KeyValue(kv) => {
                if let Some(ty) = key_text(&kv.key).and_then(|name| self.property(target, &name)) {
                    self.give(&kv.value, ty);
                }
            }
            // `{ count }` of an `i32` where an `i64` goes: the emitter writes it as `{ count: count }`.
            Prop::Shorthand(name) => {
                if let Some(ty) = self.property(target, &name.sym) {
                    self.give(&Expr::Ident(name.clone()), ty);
                }
            }
            _ => {}
        }
    }

    fn give_name(&mut self, name: &Ident, value: &Expr) {
        if let Some(ty) = self.declared.get(&name.span).copied() {
            self.give(value, ty);
        }
    }

    fn give_arguments(&mut self, signature: &Signature, args: &[ExprOrSpread], (types, given): (&[u32], &[TypeId])) {
        let map: Vec<(u32, TypeId)> = types.iter().copied().zip(given.iter().copied()).collect();
        for (at, arg) in args.iter().enumerate() {
            if arg.spread.is_some() {
                return;
            }
            let last = signature.params.last().filter(|last| last.rest);
            let ty = match signature.params.get(at).filter(|param| !param.rest) {
                Some(param) => Some(param.ty),
                None => last.and_then(|rest| self.element(rest.ty, (at + 1).saturating_sub(signature.params.len()))),
            };
            let Some(mut ty) = ty else { return };
            if !map.is_empty() {
                ty = self.types.substitute(ty, &map);
            }
            self.give(&arg.expr, ty);
        }
    }

    /// Whether a number of type `from` becomes an integer of 64 bits where a `target` is kept.
    fn is_widened(&self, from: TypeId, target: TypeId) -> bool {
        let is_long = self.numbers(target).is_some_and(Numeric::is_long);
        let members = self.types.members(target);
        // What is a `number` there stays one.
        let has_number = members.iter().any(|member| {
            let of = self.types.get(*member);
            matches!(of, Type::Number) || matches!(of, Type::Native(native) if !Numeric::Native(*native).is_long())
        });
        is_long && !has_number && self.numbers(from).is_some_and(|from| !from.is_long())
    }

    /// The type of the property `name` of an object of type `ty`, which may be `null`.
    fn property(&mut self, ty: TypeId, name: &str) -> Option<TypeId> {
        self.types.members(ty).into_iter().find_map(|member| {
            let properties = self.types.object_properties(member)?;
            properties.into_iter().find(|property| property.name == name).map(|property| property.ty)
        })
    }

    /// The type of the element `at` of a list of type `ty`.
    fn element(&mut self, ty: TypeId, at: usize) -> Option<TypeId> {
        self.types.members(ty).into_iter().find_map(|member| {
            let member = self.types.expand(member);
            match self.types.get(member) {
                Type::Array { element, .. } => Some(*element),
                Type::Tuple { elements, .. } => elements.get(at).copied(),
                _ => None,
            }
        })
    }

    fn signature(&mut self, ty: TypeId, at: usize) -> Option<Signature> {
        self.types.members(ty).into_iter().find_map(|member| {
            let member = self.types.expand(member);
            match self.types.get(member) {
                Type::Object { calls, .. } => calls.get(at).cloned(),
                _ => None,
            }
        })
    }

    /// What a function of type `ty` gives.
    fn result(&mut self, ty: TypeId) -> Option<TypeId> {
        self.signature(ty, 0).map(|signature| signature.ret)
    }

    fn note_result(&mut self, function: Span, ty: Option<TypeId>) {
        if let Some(result) = ty.and_then(|ty| self.result(ty)) {
            self.results.insert(function, result);
        }
    }

    /// Enters a function that gives a `given`: the values that it returns are of that type, or of the one that its
    /// promise has.
    fn enter(&mut self, given: Option<TypeId>, is_async: bool, is_generator: bool) {
        let given = given.filter(|_| !is_generator);
        let returned = if is_async { given.and_then(|ty| self.types.promised(ty)) } else { given };
        self.returns.push(returned);
    }

    /// Notes the results of the methods of `class`, and the values that its fields start with.
    fn members(&mut self, class: &Class) {
        let of =
            self.program.classes.iter().find(|known| {
                known.file == self.file && class.span.lo <= known.decl.lo && known.decl.hi <= class.span.hi
            });
        let Some(of) = of else { return };
        for member in &class.body {
            let (name, is_static) = match member {
                ClassMember::Method(method) => (key_text(&method.key), method.is_static),
                ClassMember::PrivateMethod(method) => (Some(format!("#{}", method.key.name)), method.is_static),
                ClassMember::ClassProp(prop) => (key_text(&prop.key), prop.is_static),
                ClassMember::PrivateProp(prop) => (Some(format!("#{}", prop.key.name)), prop.is_static),
                _ => continue,
            };
            let Some(name) = name else { continue };
            let ty = if is_static {
                of.statics.iter().find(|property| property.name == name).map(|property| property.ty)
            } else {
                self.property(of.instance, &name)
            };
            let Some(ty) = ty else { continue };
            match member {
                ClassMember::Method(method) => self.note_member(&method.function, ty),
                ClassMember::PrivateMethod(method) => self.note_member(&method.function, ty),
                ClassMember::ClassProp(prop) => prop.value.iter().for_each(|value| self.give(value, ty)),
                ClassMember::PrivateProp(prop) => prop.value.iter().for_each(|value| self.give(value, ty)),
                _ => {}
            }
        }
    }

    /// A method has the type of a function, and an accessor the one of what it gives.
    fn note_member(&mut self, function: &Function, ty: TypeId) {
        let own = self.program.implementation_at(self.file, function.span).unwrap_or(ty);
        let result = self.result(own).unwrap_or(own);
        self.results.insert(function.span, result);
    }

    fn construct(&self, class: &Expr) -> Option<Signature> {
        let ty = self.type_of(class)?;
        self.program.classes.iter().find(|known| known.value == ty).map(|known| known.construct.clone())
    }

    /// The parts of `expr`, one of which is its value.
    fn join(&mut self, expr: &Expr, parts: &[&Expr]) {
        if let Some(ty) = self.type_of(expr) {
            for part in parts {
                self.give(part, ty);
            }
        }
    }

    fn binary(&mut self, expr: &Expr, op: BinaryOp, left: &Expr, right: &Expr) {
        if is_choice(op) {
            // The left part of `&&` is its value only when it is false, 0 or empty.
            let parts = [left, right];
            return self.join(expr, if op == BinaryOp::LogicalAnd { &parts[..0] } else { &parts });
        }
        self.operator(expr.span(), op, (self.type_of(left), self.type_of(right)));
    }

    fn unary(&mut self, expr: &Expr, unary: &UnaryExpr) {
        self.literal(expr);
        let left = self.numeric(&unary.arg);
        if unary.op == UnaryOp::TypeOf && left.is_some_and(Numeric::is_long) {
            self.facts.kinds.insert(unary.span);
        }
        self.facts.operands.insert(unary.span, Operands { left, right: None });
    }

    fn update(&mut self, update: &UpdateExpr) {
        self.updated.insert(node(&update.arg));
        let left = self.long_of(&update.arg).or_else(|| self.numeric(&update.arg));
        self.facts.operands.insert(update.span, Operands { left, right: None });
    }

    fn operator(&mut self, at: Span, op: BinaryOp, (left, right): (Option<TypeId>, Option<TypeId>)) {
        let numbers = |ty: Option<TypeId>| ty.and_then(|ty| self.numbers(ty));
        let operands = Operands { left: numbers(left), right: numbers(right) };
        if matches!(op, BinaryOp::EqEqEq | BinaryOp::NotEqEq) {
            let unknown = |ty: Option<TypeId>| {
                ty.is_none_or(|ty| {
                    let types = self.types.members(ty);
                    types.iter().any(|one| matches!(self.types.get(*one), Type::Unknown | Type::Param(_)))
                })
            };
            let is_long = |side: Option<Numeric>| side.is_some_and(Numeric::is_long);
            let is_short = |side: Option<Numeric>| side.is_some_and(|side| !side.is_long());
            let (a, b) = (operands.left, operands.right);
            let is_mixed =
                is_long(a) && (is_short(b) || unknown(right)) || is_long(b) && (is_short(a) || unknown(left));
            if is_mixed || unknown(left) && unknown(right) {
                self.facts.mixed.insert(at);
            }
        }
        self.facts.operands.insert(at, operands);
    }

    fn assignment(&mut self, assign: &AssignExpr) {
        let target = match &assign.left {
            AssignTarget::Simple(SimpleAssignTarget::Ident(name)) => {
                let symbol = self.program.symbol_of(self.file, &name.id);
                symbol.map(|symbol| self.program.symbols[symbol].ty)
            }
            AssignTarget::Simple(SimpleAssignTarget::Member(member)) => {
                let read = self.type_of(&Expr::Member(member.clone()));
                read.or_else(|| {
                    let MemberProp::Ident(name) = &member.prop else { return None };
                    let object = self.type_of(&member.obj)?;
                    self.property(object, &name.sym)
                })
            }
            _ => None,
        };
        let Some(target) = target else { return };
        match assign.op {
            AssignOp::Assign | AssignOp::AndAssign | AssignOp::OrAssign | AssignOp::NullishAssign => {
                self.give(&assign.right, target);
            }
            op => {
                let right = self.type_of(&assign.right);
                self.operator(assign.span, operator_of(op), (Some(target), right));
            }
        }
    }

    /// Notes the type of the integers of `expr`, when it is an operation of `rt:num` whose type arguments are at `at`.
    fn operation(&mut self, expr: &Expr, at: Span) {
        let named = match expr {
            Expr::Paren(paren) => return self.operation(&paren.expr, at),
            Expr::TsInstantiation(of) => return self.operation(&of.expr, at),
            _ => node(expr),
        };
        if self.facts.integers.contains_key(&named) || !is_operation(self.program, self.file, expr) {
            return;
        }
        let given = self.program.type_arguments_at(self.file, at).and_then(|given| given.arguments.first());
        let native = given.and_then(|ty| match self.types.get(*ty) {
            Type::Native(native) => Some(*native),
            _ => None,
        });
        self.facts.integers.insert(named, native);
    }

    fn call(&mut self, call: &CallExpr) {
        if let Callee::Expr(callee) = &call.callee {
            self.operation(callee, call.span);
        }
        let signature = match &call.callee {
            Callee::Super(_) => self.bases.last().cloned().flatten(),
            Callee::Import(_) => None,
            Callee::Expr(callee) => {
                let at = self.program.overload_at(self.file, call.span).unwrap_or(0);
                self.type_of(callee).and_then(|ty| self.signature(ty, at))
            }
        };
        self.arguments(call.span, signature, &call.args);
    }

    fn new_object(&mut self, new: &NewExpr) {
        let signature = self.construct(&new.callee);
        self.arguments(new.span, signature, new.args.as_deref().unwrap_or_default());
    }

    fn arguments(&mut self, at: Span, signature: Option<Signature>, args: &[ExprOrSpread]) {
        let Some(signature) = signature else { return };
        let given = self.program.type_arguments_at(self.file, at).map(|given| given.arguments.clone());
        let given = given.unwrap_or_default();
        self.give_arguments(&signature, args, (&signature.type_params, &given));
    }

    /// The attributes of a component, which are the properties of its first parameter.
    fn props(&mut self, element: &JSXElement) {
        let JSXElementName::Ident(name) = &element.opening.name else { return };
        let Some(symbol) = self.program.symbol_of(self.file, name) else { return };
        let ty = self.program.symbols[symbol].ty;
        let Some(props) = self.signature(ty, 0).and_then(|signature| Some(signature.params.first()?.ty)) else {
            return;
        };
        for attr in &element.opening.attrs {
            let JSXAttrOrSpread::JSXAttr(attr) = attr else { continue };
            let Some(JSXAttrValue::JSXExprContainer(container)) = &attr.value else { continue };
            let rtc_swc::ast::JSXAttrName::Ident(key) = &attr.name else { continue };
            if let (JSXExpr::Expr(value), Some(ty)) = (&container.expr, self.property(props, &key.sym)) {
                self.give(value, ty);
            }
        }
    }
}

/// The operator of a compound assignment.
pub(crate) fn operator_of(op: AssignOp) -> BinaryOp {
    match op {
        AssignOp::SubAssign => BinaryOp::Sub,
        AssignOp::MulAssign => BinaryOp::Mul,
        AssignOp::DivAssign => BinaryOp::Div,
        AssignOp::ModAssign => BinaryOp::Mod,
        AssignOp::ExpAssign => BinaryOp::Exp,
        AssignOp::LShiftAssign => BinaryOp::LShift,
        AssignOp::RShiftAssign => BinaryOp::RShift,
        AssignOp::ZeroFillRShiftAssign => BinaryOp::ZeroFillRShift,
        AssignOp::BitOrAssign => BinaryOp::BitOr,
        AssignOp::BitXorAssign => BinaryOp::BitXor,
        AssignOp::BitAndAssign => BinaryOp::BitAnd,
        _ => BinaryOp::Add,
    }
}

/// Whether the value of the operator is one of its sides.
fn is_choice(op: BinaryOp) -> bool {
    matches!(op, BinaryOp::LogicalOr | BinaryOp::LogicalAnd | BinaryOp::NullishCoalescing)
}

/// The name of a property that is written without computing it.
fn key_text(key: &PropName) -> Option<String> {
    match key {
        PropName::Ident(name) => Some(name.sym.to_string()),
        PropName::Str(text) => Some(text.value.to_string_lossy().into_owned()),
        PropName::Num(number) => Some(rtc_types::number_text(number.value)),
        PropName::Computed(_) | PropName::BigInt(_) => None,
    }
}
