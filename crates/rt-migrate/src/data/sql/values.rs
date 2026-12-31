//! What the code says of the values of a query: a library leaves out one that is `undefined`, and SQL does not.

use std::collections::HashMap;

use rtc_swc::ast::{
    BinaryOp, Callee, Decl, Expr, Function, Lit, ModuleItem, Pat, TsEntityName, TsInterfaceDecl, TsKeywordTypeKind,
    TsLit, TsType, TsTypeElement, TsUnionOrIntersectionType,
};
use rtc_syntax::walk::{Visit, walk_decl, walk_expr};

use crate::data::facts::{Facts, Origin, origin};
use crate::react::values::{awaited, member, peeled};

/// How many types may be one behind another.
const STEPS: usize = 16;

/// A type, in the file whose names it has.
#[derive(Clone, Copy)]
pub enum Type<'a> {
    Written(usize, &'a TsType),
    Interface(usize, &'a TsInterfaceDecl),
}

/// A field of an object: its name, its type and whether it may not be there.
pub struct Property<'a> {
    pub name: String,
    pub ty: Type<'a>,
    pub is_optional: bool,
}

/// Where a variable has its value from.
#[derive(Clone, Copy)]
enum Source<'a> {
    Type(&'a TsType),
    Value(&'a Expr),
}

/// The variables of a statement of the first level of a file.
pub struct Scope<'r, 'a> {
    facts: &'r [Facts<'a>],
    pub file: usize,
    /// Whether `null` is a value.
    pub takes_null: bool,
    /// A name that is declared twice has nothing here.
    variables: HashMap<String, Option<Source<'a>>>,
}

struct Collected<'a>(HashMap<String, Option<Source<'a>>>);

impl<'a> Collected<'a> {
    fn add(&mut self, pat: &'a Pat, value: Option<&'a Expr>) {
        match pat {
            Pat::Ident(own) => {
                let annotation = own.type_ann.as_ref().map(|own| Source::Type(own.type_ann.as_ref()));
                let source = annotation.filter(|_| !own.id.optional).or(value.map(Source::Value));
                let name = own.id.sym.to_string();
                let own = if self.0.contains_key(&name) { None } else { source };
                self.0.insert(name, own);
            }
            // The value of a parameter with a default is of its type.
            Pat::Assign(own) => self.add(&own.left, Some(&own.right)),
            _ => {}
        }
    }

    fn function(&mut self, own: &'a Function) {
        own.params.iter().for_each(|own| self.add(&own.pat, None));
    }
}

impl<'a> Visit<'a> for Collected<'a> {
    fn decl(&mut self, decl: &'a Decl) {
        match decl {
            Decl::Fn(own) => self.function(&own.function),
            Decl::Var(own) => own.decls.iter().for_each(|own| self.add(&own.name, own.init.as_deref())),
            _ => {}
        }
        walk_decl(self, decl);
    }

    fn expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Arrow(own) => own.params.iter().for_each(|own| self.add(own, None)),
            Expr::Fn(own) => self.function(&own.function),
            _ => {}
        }
        walk_expr(self, expr);
    }
}

impl<'r, 'a> Scope<'r, 'a> {
    pub fn of(facts: &'r [Facts<'a>], file: usize, item: &'a ModuleItem) -> Self {
        let mut collected = Collected(HashMap::new());
        collected.item(item);
        Self { facts, file, takes_null: false, variables: collected.0 }
    }

    /// Whether the code says that a value is there: not `undefined`, nor `null` when that is no value.
    pub fn is_there(&self, expr: &Expr) -> bool {
        self.is_there_in(expr, STEPS)
    }

    fn is_there_in(&self, expr: &Expr, steps: usize) -> bool {
        let Some(steps) = steps.checked_sub(1) else { return false };
        match peeled(expr) {
            Expr::Lit(own) => self.takes_null || !matches!(own, Lit::Null(_)),
            Expr::Unary(own) => !matches!(own.op, rtc_swc::ast::UnaryOp::Void),
            Expr::Bin(own) if matches!(own.op, BinaryOp::NullishCoalescing) => self.is_there_in(&own.right, steps),
            Expr::Bin(own) if matches!(own.op, BinaryOp::LogicalAnd | BinaryOp::LogicalOr) => {
                self.is_there_in(&own.left, steps) && self.is_there_in(&own.right, steps)
            }
            Expr::Tpl(_)
            | Expr::Array(_)
            | Expr::Object(_)
            | Expr::New(_)
            | Expr::Update(_)
            | Expr::Bin(_)
            | Expr::TsNonNull(_) => true,
            Expr::Cond(own) => self.is_there_in(&own.cons, steps) && self.is_there_in(&own.alt, steps),
            Expr::Call(call) if is_converted(call) => true,
            Expr::Ident(name) if let Some(Some(Source::Value(value))) = self.variables.get(&*name.sym) => {
                self.is_there_in(awaited(value), steps)
                    || self.type_in(expr, steps).is_some_and(|ty| self.has_value(ty, steps))
            }
            own => self.type_in(own, steps).is_some_and(|ty| self.has_value(ty, steps)),
        }
    }

    /// The type of an expression, when the code has it written.
    pub fn type_of(&self, expr: &Expr) -> Option<Type<'a>> {
        self.type_in(expr, STEPS)
    }

    fn type_in(&self, expr: &Expr, steps: usize) -> Option<Type<'a>> {
        let steps = steps.checked_sub(1)?;
        match awaited(expr) {
            Expr::Ident(name) => match (*self.variables.get(&*name.sym)?)? {
                Source::Type(ty) => Some(Type::Written(self.file, ty)),
                Source::Value(value) => self.written(value, steps),
            },
            own => {
                let (object, name) = member(own)?;
                let ty = self.type_in(object, steps)?;
                self.fields_in(ty, steps)?
                    .into_iter()
                    .find(|own| own.name == name && !own.is_optional)
                    .map(|own| own.ty)
            }
        }
    }

    /// The type that a declared value says: `value as T`, or a call with it, as `validate<T>(…)`.
    fn written(&self, value: &'a Expr, steps: usize) -> Option<Type<'a>> {
        match awaited(value) {
            Expr::TsAs(own) => Some(Type::Written(self.file, &own.type_ann)),
            Expr::Call(own) => {
                let Callee::Expr(callee) = &own.callee else { return None };
                let is_validated = match peeled(callee) {
                    Expr::Ident(name) => &*name.sym == "validate",
                    callee => member(callee).is_some_and(|(_, name)| name == "body"),
                };
                let given = own.type_args.as_deref().filter(|_| is_validated)?;
                given.params.first().map(|ty| Type::Written(self.file, ty))
            }
            own => self.type_in(own, steps),
        }
    }

    /// The fields of an object of a type, when all of them are known.
    pub fn fields(&self, ty: Type<'a>) -> Option<Vec<Property<'a>>> {
        self.fields_in(ty, STEPS)
    }

    fn fields_in(&self, ty: Type<'a>, steps: usize) -> Option<Vec<Property<'a>>> {
        let steps = steps.checked_sub(1)?;
        match self.declared(ty, steps)? {
            Type::Interface(file, own) if own.extends.is_empty() => members(file, &own.body.body),
            Type::Written(file, TsType::TsTypeLit(own)) => members(file, &own.members),
            _ => None,
        }
    }

    /// The type behind its names.
    fn declared(&self, ty: Type<'a>, steps: usize) -> Option<Type<'a>> {
        let steps = steps.checked_sub(1)?;
        let Type::Written(file, TsType::TsTypeRef(own)) = ty else { return Some(ty) };
        let TsEntityName::Ident(name) = &own.type_name else { return None };
        if own.type_params.is_some() {
            return None;
        }
        let Some(Origin::Own(key)) = origin(self.facts, file, &name.sym) else { return Some(ty) };
        let facts = &self.facts[key.file];
        if let Some(own) = facts.interfaces.get(&key.name) {
            return Some(Type::Interface(key.file, own));
        }
        self.declared(Type::Written(key.file, facts.types.get(&key.name)?.value), steps)
    }

    fn has_value(&self, ty: Type<'a>, steps: usize) -> bool {
        let Some(steps) = steps.checked_sub(1) else { return false };
        match self.declared(ty, steps) {
            Some(Type::Interface(..)) => true,
            Some(Type::Written(file, own)) => match own {
                TsType::TsKeywordType(own) => {
                    matches!(
                        own.kind,
                        TsKeywordTypeKind::TsStringKeyword
                            | TsKeywordTypeKind::TsNumberKeyword
                            | TsKeywordTypeKind::TsBooleanKeyword
                            | TsKeywordTypeKind::TsBigIntKeyword
                    ) || self.takes_null && own.kind == TsKeywordTypeKind::TsNullKeyword
                }
                TsType::TsLitType(own) => !matches!(own.lit, TsLit::Tpl(_)),
                TsType::TsArrayType(_) | TsType::TsTupleType(_) | TsType::TsTypeLit(_) => true,
                TsType::TsParenthesizedType(own) => self.has_value(Type::Written(file, &own.type_ann), steps),
                TsType::TsUnionOrIntersectionType(own) => {
                    let has_value = |own: &&'a TsType| self.has_value(Type::Written(file, own), steps);
                    match own {
                        TsUnionOrIntersectionType::TsUnionType(own) => {
                            own.types.iter().map(AsRef::as_ref).all(|own| has_value(&own))
                        }
                        // `string & MinLength<1>` is a text.
                        TsUnionOrIntersectionType::TsIntersectionType(own) => {
                            own.types.iter().map(AsRef::as_ref).any(|own| has_value(&own))
                        }
                    }
                }
                TsType::TsTypeRef(own) => is_known(&own.type_name),
                _ => false,
            },
            None => false,
        }
    }
}

/// Whether a type of the language or of `rt:validate` has a value always.
fn is_known(name: &TsEntityName) -> bool {
    const KNOWN: [&str; 5] = ["Array", "Date", "Email", "Iso8601", "Uuid"];
    matches!(name, TsEntityName::Ident(own) if KNOWN.contains(&&*own.sym))
}

/// `Number(…)`, `String(…)` and the like, which always give a value.
fn is_converted(call: &rtc_swc::ast::CallExpr) -> bool {
    const FUNCTIONS: [&str; 5] = ["Boolean", "Number", "String", "parseFloat", "parseInt"];
    const METHODS: [&str; 9] = [
        "randomUUID",
        "slice",
        "toISOString",
        "toLowerCase",
        "toString",
        "toUpperCase",
        "trim",
        "replaceAll",
        "padStart",
    ];
    let Callee::Expr(callee) = &call.callee else { return false };
    match peeled(callee) {
        Expr::Ident(name) => FUNCTIONS.contains(&&*name.sym),
        // Behind `?.` there may be nothing.
        own @ Expr::Member(_) => member(own).is_some_and(|(_, name)| METHODS.contains(&name.as_str())),
        _ => false,
    }
}

fn members<'a>(file: usize, all: &'a [TsTypeElement]) -> Option<Vec<Property<'a>>> {
    let one = |own: &'a TsTypeElement| {
        let TsTypeElement::TsPropertySignature(own) = own else { return None };
        let Expr::Ident(name) = own.key.as_ref() else { return None };
        let ty = Type::Written(file, own.type_ann.as_ref()?.type_ann.as_ref());
        Some(Property { name: name.sym.to_string(), ty, is_optional: own.optional })
    };
    all.iter().map(one).collect()
}
