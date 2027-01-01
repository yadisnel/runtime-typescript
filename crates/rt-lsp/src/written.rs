//! The types as the program writes them. Two interfaces with the same members are one type for the checker, so the type
//! of a value does not say which of them its members are of. The annotations do: that of its variable, of its parameter,
//! of the function that gives it or of the member that holds it.

use std::collections::HashMap;
use std::rc::Rc;

use rt_lint::names::str_text;
use rtc_swc::ast::{
    ArrowExpr, ArrowFunctionBody, CallExpr, Callee, Class, ClassMember, Decl, DefaultDecl, Expr, ExprOrSpread, ForHead,
    Function, Ident, JSXAttr, JSXAttrName, JSXAttrOrSpread, JSXAttrValue, JSXElement, JSXElementName, JSXExpr,
    MemberProp, ModuleDecl, ModuleItem, ObjectPatProp, Param, ParamOrTsParamProp, Pat, Prop, PropOrSpread, Stmt,
    TsEntityName, TsKeywordTypeKind, TsParamPropParam, TsType, TsTypeElement, TsTypeOperatorOp,
    TsUnionOrIntersectionType, VarDeclarator,
};
use rtc_syntax::walk::{self, Visit};

use crate::members::{Members, key, private};
use crate::names::{Place, Unit, Units};

/// How many steps lead from a value to its annotation at most: a variable may be given by one that it gives.
const DEEPEST: usize = 32;
/// The methods of a list whose function takes an element first.
const OF_ELEMENTS: [&str; 10] =
    ["every", "filter", "find", "findIndex", "findLast", "findLastIndex", "flatMap", "forEach", "map", "some"];

/// A type, with the source that writes it.
type Written<'a> = (usize, &'a TsType);

/// What says the type of a name, of a pattern or of an object.
#[derive(Clone)]
enum Said<'a> {
    /// Its annotation.
    Type(&'a TsType),
    /// The value that it takes.
    Value(&'a Expr),
    /// A parameter of the function that takes it.
    Argument(&'a Expr, usize),
    /// A prop of the component that takes it.
    Attribute(&'a Ident, &'a str),
    /// The list that it is an element of.
    Element(Rc<Said<'a>>),
    /// The pattern or the object that it is a member of.
    Member(Place, String),
}

/// The annotations of a function.
struct Signature<'a> {
    params: Vec<Option<&'a TsType>>,
    returns: Option<&'a TsType>,
}

/// The annotations of a program, by where each name is written.
#[derive(Default)]
pub struct Annotations<'a> {
    said: HashMap<Place, Said<'a>>,
    functions: HashMap<Place, Signature<'a>>,
}

impl<'a> Annotations<'a> {
    /// Gathers them.
    #[must_use]
    pub fn of(units: &Units<'a>) -> Self {
        let mut all = Self::default();
        for unit in units.0.values() {
            walk::walk_module(&mut Gather { all: &mut all, source: unit.source, returns: Vec::new() }, unit.ast);
        }
        all
    }
}

/// Reads the annotations to find the declaration that has the members of a value.
pub struct Reader<'r, 'u, 'a> {
    /// The declarations with members.
    pub members: &'r Members<'u, 'a>,
    /// The modules.
    pub units: &'u Units<'a>,
    /// The annotations.
    pub annotations: &'r Annotations<'a>,
}

impl<'a> Reader<'_, '_, 'a> {
    /// The declaration of the type of a value.
    #[must_use]
    pub fn of_value(&self, unit: &Unit<'a>, value: &Expr) -> Option<Place> {
        self.declaration(self.value(unit, value, DEEPEST)?)
    }

    /// The declaration of the type that the program gives to an object or to a pattern.
    #[must_use]
    pub fn of_place(&self, place: Place) -> Option<Place> {
        self.declaration(self.place(place, DEEPEST)?)
    }

    /// The declaration of the props of a component.
    #[must_use]
    pub fn of_props(&self, unit: &Unit<'a>, component: &Ident) -> Option<Place> {
        self.declaration(self.parameter(self.named(unit, component)?, 0)?)
    }

    fn named(&self, unit: &Unit<'a>, ident: &Ident) -> Option<Place> {
        let place = self.units.named(unit, ident)?;
        Some(self.units.behind(place).unwrap_or(place))
    }

    fn parameter(&self, function: Place, at: usize) -> Option<Written<'a>> {
        let known = self.annotations.functions.get(&function)?;
        Some((function.source, *known.params.get(at)?.as_ref()?))
    }

    fn place(&self, place: Place, left: usize) -> Option<Written<'a>> {
        self.said(place.source, self.annotations.said.get(&place)?, left)
    }

    fn said(&self, source: usize, said: &Said<'a>, left: usize) -> Option<Written<'a>> {
        let left = left.checked_sub(1)?;
        let unit = self.units.0.get(&source)?;
        match said {
            Said::Type(ty) => Some((source, ty)),
            Said::Value(value) => self.value(unit, value, left),
            Said::Argument(callee, at) => self.parameter(self.function(unit, callee, left)?, *at),
            Said::Attribute(component, name) => {
                self.member(self.parameter(self.named(unit, component)?, 0)?, name, left)
            }
            Said::Element(list) => element(self.said(source, list, left)?),
            Said::Member(owner, name) => self.member(self.place(*owner, left)?, name, left),
        }
    }

    fn value(&self, unit: &Unit<'a>, value: &Expr, left: usize) -> Option<Written<'a>> {
        let left = left.checked_sub(1)?;
        match value {
            Expr::Ident(ident) => self.place(self.named(unit, ident)?, left),
            Expr::Paren(inner) => self.value(unit, &inner.expr, left),
            Expr::TsNonNull(inner) => self.value(unit, &inner.expr, left),
            Expr::Await(inner) => {
                let (source, ty) = self.value(unit, &inner.arg, left)?;
                Some((source, argument(ty, &["Promise"]).unwrap_or(ty)))
            }
            Expr::Call(CallExpr { callee: Callee::Expr(callee), .. }) => {
                let function = self.function(unit, callee, left)?;
                Some((function.source, self.annotations.functions.get(&function)?.returns?))
            }
            Expr::Member(member) => {
                let object = self.value(unit, &member.obj, left)?;
                match &member.prop {
                    MemberProp::Ident(name) => self.member(object, &name.sym, left),
                    MemberProp::PrivateName(_) => None,
                    MemberProp::Computed(_) => element(object),
                }
            }
            _ => None,
        }
    }

    /// The function that a call calls.
    fn function(&self, unit: &Unit<'a>, callee: &Expr, left: usize) -> Option<Place> {
        match callee {
            Expr::Ident(ident) => self.named(unit, ident),
            Expr::Member(member) => {
                let MemberProp::Ident(name) = &member.prop else { return None };
                let owner = self.declaration(self.value(unit, &member.obj, left.checked_sub(1)?)?)?;
                self.members.declared(owner, &name.sym)
            }
            _ => None,
        }
    }

    fn member(&self, of: Written<'a>, name: &str, left: usize) -> Option<Written<'a>> {
        self.place(self.members.declared(self.declaration(of)?, name)?, left)
    }

    /// The declaration that a type names, or the object type that it is.
    fn declaration(&self, (source, ty): Written<'a>) -> Option<Place> {
        let ty = argument(ty, &["Promise"]).unwrap_or(ty);
        match ty {
            TsType::TsParenthesizedType(inner) => self.declaration((source, &inner.type_ann)),
            TsType::TsTypeLit(literal) => Some(Place::of(source, literal)),
            TsType::TsTypeRef(reference) => {
                let TsEntityName::Ident(name) = &reference.type_name else { return None };
                self.named(self.units.0.get(&source)?, name)
            }
            TsType::TsUnionOrIntersectionType(TsUnionOrIntersectionType::TsUnionType(parts)) => {
                let mut some = parts.types.iter().filter(|part| !is_nothing(part));
                let only = some.next()?;
                if some.next().is_some() { None } else { self.declaration((source, only)) }
            }
            _ => None,
        }
    }
}

const fn is_nothing(ty: &TsType) -> bool {
    use TsKeywordTypeKind::{TsNullKeyword, TsUndefinedKeyword};
    matches!(ty, TsType::TsKeywordType(word) if matches!(word.kind, TsNullKeyword | TsUndefinedKeyword))
}

/// The argument of a type that is one of some generic ones with a single parameter.
fn argument<'a>(ty: &'a TsType, of: &[&str]) -> Option<&'a TsType> {
    let TsType::TsTypeRef(reference) = ty else { return None };
    let TsEntityName::Ident(name) = &reference.type_name else { return None };
    let given = reference.type_params.as_ref()?.params.first()?;
    of.contains(&&*name.sym).then_some(&**given)
}

/// The type of the elements of a list.
fn element((source, ty): Written<'_>) -> Option<Written<'_>> {
    match ty {
        TsType::TsArrayType(list) => Some((source, &list.elem_type)),
        TsType::TsParenthesizedType(inner) => element((source, &inner.type_ann)),
        TsType::TsTypeOperator(read) if read.op == TsTypeOperatorOp::ReadOnly => element((source, &read.type_ann)),
        _ => Some((source, argument(ty, &["Array", "ReadonlyArray"])?)),
    }
}

/// The annotation of a pattern.
fn annotation(pat: &Pat) -> Option<&TsType> {
    let written = match pat {
        Pat::Ident(name) => &name.type_ann,
        Pat::Object(object) => &object.type_ann,
        Pat::Array(array) => &array.type_ann,
        Pat::Assign(assign) => return annotation(&assign.left),
        _ => return None,
    };
    written.as_ref().map(|written| &*written.type_ann)
}

fn signature(function: &Function) -> Signature<'_> {
    let params = function.params.iter().map(|param: &Param| annotation(&param.pat)).collect();
    Signature { params, returns: function.return_type.as_ref().map(|ty| &*ty.type_ann) }
}

/// Gathers the annotations of a module.
struct Gather<'g, 'a> {
    all: &'g mut Annotations<'a>,
    source: usize,
    /// What each of the functions around gives.
    returns: Vec<Option<&'a TsType>>,
}

impl<'a> Gather<'_, 'a> {
    /// Notes what says the type of a pattern, and of each name in it. Its annotation goes first.
    fn give(&mut self, pat: &'a Pat, said: Option<Said<'a>>) {
        let Some(said) = annotation(pat).map(Said::Type).or(said) else { return };
        match pat {
            Pat::Ident(name) => {
                self.all.said.insert(Place::of(self.source, &name.id), said);
            }
            Pat::Assign(assign) => self.give(&assign.left, Some(said)),
            Pat::Array(array) => {
                let said = Rc::new(said);
                for one in array.elems.iter().flatten().filter(|one| !matches!(one, Pat::Rest(_))) {
                    self.give(one, Some(Said::Element(Rc::clone(&said))));
                }
            }
            Pat::Object(object) => {
                let place = Place::of(self.source, object);
                self.all.said.insert(place, said);
                for prop in &object.props {
                    match prop {
                        ObjectPatProp::KeyValue(pair) => {
                            if let Some((name, _)) = key(self.source, &pair.key) {
                                self.give(&pair.value, Some(Said::Member(place, name)));
                            }
                        }
                        ObjectPatProp::Assign(assign) => {
                            let name = &assign.key.id;
                            let said = Said::Member(place, name.sym.to_string());
                            self.all.said.insert(Place::of(self.source, name), said);
                        }
                        ObjectPatProp::Rest(_) => {}
                    }
                }
            }
            _ => {}
        }
    }

    /// Notes what says the type of the objects that a value is made of.
    fn expect(&mut self, value: &'a Expr, said: Said<'a>) {
        match value {
            Expr::Paren(inner) => self.expect(&inner.expr, said),
            Expr::Cond(either) => {
                self.expect(&either.cons, said.clone());
                self.expect(&either.alt, said);
            }
            Expr::Array(list) => {
                let said = Rc::new(said);
                for one in list.elems.iter().flatten().filter(|one| one.spread.is_none()) {
                    self.expect(&one.expr, Said::Element(Rc::clone(&said)));
                }
            }
            Expr::Object(object) => {
                let place = Place::of(self.source, object);
                self.all.said.insert(place, said);
                for prop in &object.props {
                    if let PropOrSpread::Prop(prop) = prop
                        && let Prop::KeyValue(pair) = prop.as_ref()
                        && let Some((name, _)) = key(self.source, &pair.key)
                    {
                        self.expect(&pair.value, Said::Member(place, name));
                    }
                }
            }
            _ => {}
        }
    }

    fn variable(&mut self, variable: &'a VarDeclarator) {
        let value = variable.init.as_deref();
        self.give(&variable.name, value.map(Said::Value));
        if let (Some(ty), Some(value)) = (annotation(&variable.name), value) {
            self.expect(value, Said::Type(ty));
        }
        let Pat::Ident(name) = &variable.name else { return };
        let known = match value {
            Some(Expr::Arrow(arrow)) => Signature {
                params: arrow.params.iter().map(annotation).collect(),
                returns: arrow.return_type.as_ref().map(|ty| &*ty.type_ann),
            },
            Some(Expr::Fn(function)) => signature(&function.function),
            _ => return,
        };
        self.all.functions.insert(Place::of(self.source, &name.id), known);
    }

    /// The arguments of a call: what each object is, and the element that a function takes of the list it goes over.
    fn arguments(&mut self, callee: &'a Expr, args: &'a [ExprOrSpread]) {
        for (at, arg) in args.iter().enumerate().take_while(|(_, arg)| arg.spread.is_none()) {
            self.expect(&arg.expr, Said::Argument(callee, at));
        }
        let Expr::Member(member) = callee else { return };
        let MemberProp::Ident(name) = &member.prop else { return };
        let first = args.first().map(|arg| arg.expr.as_ref());
        if let Some(Expr::Arrow(arrow)) = first
            && let Some(param) = arrow.params.first()
            && OF_ELEMENTS.contains(&&*name.sym)
        {
            self.give(param, Some(Said::Element(Rc::new(Said::Value(&member.obj)))));
        }
    }

    fn class_members(&mut self, class: &'a Class) {
        let source = self.source;
        for member in &class.body {
            let (named, ty) = match member {
                ClassMember::ClassProp(prop) => (key(source, &prop.key), &prop.type_ann),
                ClassMember::PrivateProp(prop) => (Some(private(source, &prop.key)), &prop.type_ann),
                ClassMember::Method(method) => {
                    let Some((_, place)) = key(source, &method.key) else { continue };
                    let known = signature(&method.function);
                    if let (rtc_swc::ast::MethodKind::Getter, Some(ty)) = (method.kind, known.returns) {
                        self.all.said.insert(place, Said::Type(ty));
                    }
                    self.all.functions.insert(place, known);
                    continue;
                }
                _ => continue,
            };
            if let (Some((_, place)), Some(ty)) = (named, ty) {
                self.all.said.insert(place, Said::Type(&ty.type_ann));
            }
        }
    }

    fn arrow(&mut self, arrow: &'a ArrowExpr) {
        for param in &arrow.params {
            self.give(param, None);
        }
        let returns = arrow.return_type.as_ref().map(|ty| &*ty.type_ann);
        if let (Some(ty), ArrowFunctionBody::Expr(value)) = (returns, arrow.body.as_ref()) {
            self.expect(value, Said::Type(ty));
        }
        self.returns.push(returns);
    }
}

impl<'a> Visit<'a> for Gather<'_, 'a> {
    fn item(&mut self, item: &'a ModuleItem) {
        if let ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultDecl(export)) = item
            && let DefaultDecl::Fn(function) = &export.decl
        {
            // One without a name is declared where its export is, as its imports find it.
            let place = function
                .ident
                .as_ref()
                .map_or_else(|| Place::of(self.source, export), |name| Place::of(self.source, name));
            self.all.functions.insert(place, signature(&function.function));
        }
        walk::walk_item(self, item);
    }

    fn decl(&mut self, decl: &'a Decl) {
        match decl {
            Decl::Fn(function) => {
                let place = Place::of(self.source, &function.ident);
                self.all.functions.insert(place, signature(&function.function));
            }
            Decl::Var(var) => var.decls.iter().for_each(|one| self.variable(one)),
            _ => {}
        }
        walk::walk_decl(self, decl);
    }

    fn stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::Return(back) => {
                if let (Some(value), Some(Some(ty))) = (&back.arg, self.returns.last()) {
                    self.expect(value, Said::Type(ty));
                }
            }
            Stmt::ForOf(looping) => {
                if let ForHead::VarDecl(var) = &looping.left
                    && let Some(one) = var.decls.first()
                {
                    self.give(&one.name, Some(Said::Element(Rc::new(Said::Value(&looping.right)))));
                }
            }
            _ => {}
        }
        walk::walk_stmt(self, stmt);
    }

    fn expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Arrow(arrow) => {
                self.arrow(arrow);
                walk::walk_expr(self, expr);
                self.returns.pop();
                return;
            }
            Expr::Call(CallExpr { callee: Callee::Expr(callee), args, .. }) => self.arguments(callee, args),
            Expr::TsSatisfies(satisfies) => self.expect(&satisfies.expr, Said::Type(&satisfies.type_ann)),
            _ => {}
        }
        walk::walk_expr(self, expr);
    }

    fn function(&mut self, function: &'a Function) {
        for param in &function.params {
            self.give(&param.pat, None);
        }
        self.returns.push(function.return_type.as_ref().map(|ty| &*ty.type_ann));
        walk::walk_function(self, function);
        self.returns.pop();
    }

    fn class(&mut self, class: &'a Class) {
        self.class_members(class);
        walk::walk_class(self, class);
    }

    fn constructor(&mut self, constructor: &'a rtc_swc::ast::Constructor) {
        for param in &constructor.params {
            match param {
                ParamOrTsParamProp::Param(param) => self.give(&param.pat, None),
                ParamOrTsParamProp::TsParamProp(prop) => match &prop.param {
                    TsParamPropParam::Ident(name) => {
                        if let Some(ty) = &name.type_ann {
                            self.all.said.insert(Place::of(self.source, &name.id), Said::Type(&ty.type_ann));
                        }
                    }
                    TsParamPropParam::Assign(assign) => self.give(&assign.left, None),
                },
            }
        }
        self.returns.push(None);
        walk::walk_constructor(self, constructor);
        self.returns.pop();
    }

    fn jsx(&mut self, element: &'a JSXElement) {
        if let JSXElementName::Ident(component) = &element.opening.name {
            for attribute in &element.opening.attrs {
                if let JSXAttrOrSpread::JSXAttr(JSXAttr { name: JSXAttrName::Ident(name), value, .. }) = attribute
                    && let Some(JSXAttrValue::JSXExprContainer(held)) = value
                    && let JSXExpr::Expr(value) = &held.expr
                {
                    self.expect(value, Said::Attribute(component, &name.sym));
                }
            }
        }
        walk::walk_jsx(self, element);
    }

    fn type_element(&mut self, member: &'a TsTypeElement) {
        let (name, ty) = match member {
            TsTypeElement::TsPropertySignature(prop) if !prop.computed => (&prop.key, &prop.type_ann),
            TsTypeElement::TsGetterSignature(getter) if !getter.computed => (&getter.key, &getter.type_ann),
            TsTypeElement::TsMethodSignature(method) if !method.computed => (&method.key, &method.type_ann),
            _ => return walk::walk_type_element(self, member),
        };
        let place = match name.as_ref() {
            Expr::Ident(name) => Some(Place::of(self.source, name)),
            Expr::Lit(rtc_swc::ast::Lit::Str(text)) if !str_text(text).is_empty() => {
                let place = Place::of(self.source, text);
                Some(Place { start: place.start + 1, end: place.end - 1, ..place })
            }
            _ => None,
        };
        if let (Some(place), Some(ty)) = (place, ty) {
            if matches!(member, TsTypeElement::TsMethodSignature(_)) {
                let known = Signature { params: Vec::new(), returns: Some(&ty.type_ann) };
                self.all.functions.insert(place, known);
            } else {
                self.all.said.insert(place, Said::Type(&ty.type_ann));
            }
        }
        walk::walk_type_element(self, member);
    }
}
