//! Type aliases that need themselves (007 T013, FR-001): resolving an alias reads some parts of its type at once and
//! leaves others for when they are used, and one whose resolution comes back to it is TS2456. The walk here follows
//! the official compiler's order: it keeps the aliases, properties, annotated variables, mapped keys and type arguments
//! being resolved, and everything between the two ends of a cycle has a circular type.

use std::collections::HashMap;
use std::sync::Arc;

use rtc_swc::ast::{
    Decl, Expr, Pat, TsConditionalType, TsEntityName, TsIndexedAccessType, TsInterfaceDecl, TsLit, TsMappedType,
    TsTupleElement, TsType, TsTypeAliasDecl, TsTypeElement, TsTypeOperator, TsTypeOperatorOp, TsTypeParam,
    TsTypeParamDecl, TsTypeQueryExpr, TsTypeRef,
};
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::check_decl::Hoisted;
use crate::codes;
use crate::intern::well_known;
use crate::type_env::{
    Bound, Env, annotated_property, arguments, bind, index_names, joined, lookup, plain_name, same_env,
};
use crate::walk::{Visit, walk_type, walk_type_element};

/// The generic types of the library that are aliases: a reference reads its type arguments at once.
const LIBRARY_ALIASES: &[&str] = &[
    "Awaited",
    "Capitalize",
    "ConstructorParameters",
    "Exclude",
    "Extract",
    "FlatArray",
    "InstanceType",
    "Lowercase",
    "NoInfer",
    "NonNullable",
    "Omit",
    "OmitThisParameter",
    "Parameters",
    "Partial",
    "Pick",
    "Readonly",
    "Record",
    "Required",
    "ReturnType",
    "ThisParameterType",
    "Uncapitalize",
    "Uppercase",
];

/// How many types one list of declarations may walk: a type that grows without end stops there.
const MAX_STEPS: usize = 20_000;

/// How deep one alias instantiates others.
const MAX_DEPTH: usize = 40;

/// Where a type stands under the alias that declares it, which says whether its type arguments may wait.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    /// It is the alias's whole type.
    Whole,
    /// It is a part of it, through types that are resolved with the alias.
    Part,
    /// It is inside a template, the keys of a mapped type or a member.
    Inside,
}

impl Place {
    /// The place of a part of a type in this place.
    fn part(self) -> Self {
        if self == Place::Inside { Place::Inside } else { Place::Part }
    }
}

/// What is being resolved.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    Alias,
    /// The type arguments of a reference, an array or a tuple.
    Arguments,
    /// The declared type of a property.
    Property,
    /// The type a mapped type gives one of its properties.
    MappedProperty,
    /// The constraint of a mapped type's parameter.
    Keys,
    /// The annotation of a variable.
    Variable,
    /// The base types of an interface.
    Bases,
}

/// One step of a resolution: what is resolved, the place that identifies it and what its parameters stand for.
struct Step<'a> {
    target: Target,
    at: Span,
    name: String,
    env: Env<'a>,
    circular: bool,
}

/// An error of a cycle.
struct Found {
    official: u32,
    at: Span,
    message: String,
}

/// The walk over the types of one list of declarations.
struct Resolution<'c, 'a> {
    checker: &'c mut Checker,
    aliases: HashMap<&'a str, &'a TsTypeAliasDecl>,
    interfaces: HashMap<&'a str, Vec<&'a TsInterfaceDecl>>,
    variables: HashMap<&'a str, (&'a TsType, Span)>,
    stack: Vec<Step<'a>>,
    /// What was resolved, with whether it was circular.
    done: Vec<(Target, Span, String, Env<'a>, bool)>,
    found: Vec<Found>,
    /// The type of the alias being resolved from the start, where the errors of a mapped property go.
    current: Span,
    steps: usize,
    depth: usize,
}

fn alias_params(params: Option<&TsTypeParamDecl>) -> impl Iterator<Item = &TsTypeParam> {
    params.into_iter().flat_map(|p| &p.params)
}

/// The parameters of an alias inside its own declaration.
fn open(alias: &TsTypeAliasDecl) -> Env<'_> {
    Arc::new(alias_params(alias.type_params.as_deref()).map(|p| (&*p.name.sym, Bound::Open)).collect())
}

/// The type an element of a tuple is written with.
fn element_type(element: &TsTupleElement) -> &TsType {
    match element.ty.as_ref() {
        TsType::TsOptionalType(optional) => &optional.type_ann,
        TsType::TsRestType(rest) => &rest.type_ann,
        other => other,
    }
}

/// Whether an element spreads a type that is no array: the tuple needs it to know its elements.
fn is_variadic(element: &TsTupleElement) -> bool {
    matches!(element.ty.as_ref(), TsType::TsRestType(rest) if !matches!(rest.type_ann.as_ref(), TsType::TsArrayType(_)))
}

impl<'a> Resolution<'_, 'a> {
    /// Resolves `target` with `resolve`, unless it is done; whether its type is circular.
    fn step(
        &mut self,
        target: Target,
        (at, name): (Span, &str),
        env: &Env<'a>,
        resolve: impl FnOnce(&mut Self),
    ) -> bool {
        let known = self.done.iter().find(|(t, a, n, e, _)| *t == target && *a == at && n == name && same_env(e, env));
        if let Some((.., circular)) = known {
            return *circular;
        }
        let same = |s: &Step<'a>| s.target == target && s.at == at && s.name == name && same_env(&s.env, env);
        if let Some(start) = self.stack.iter().position(same) {
            self.stack[start..].iter_mut().for_each(|step| step.circular = true);
            return true;
        }
        if self.steps >= MAX_STEPS || self.depth >= MAX_DEPTH {
            return false;
        }
        self.depth += 1;
        self.stack.push(Step { target, at, name: name.to_owned(), env: Arc::clone(env), circular: false });
        resolve(self);
        let circular = self.stack.pop().is_some_and(|step| step.circular);
        self.depth -= 1;
        self.done.push((target, at, name.to_owned(), Arc::clone(env), circular));
        circular
    }

    fn report(&mut self, official: u32, at: Span, message: String) {
        self.found.push(Found { official, at, message });
    }

    /// Resolves the parts of an alias that are checked on their own, after every alias: the types of properties, the
    /// indexed accesses, the mapped types, the templates, and the type arguments a constraint is checked with.
    fn check_parts(&mut self, alias: &'a TsTypeAliasDecl) {
        let env = open(alias);
        let mut parts = Parts::default();
        parts.ts_type(&alias.type_ann);
        for part in parts.types {
            match part {
                TsType::TsTypeRef(reference) => {
                    let declarations = plain_name(reference).and_then(|name| self.interfaces.get(name));
                    let mut lists = declarations.into_iter().flatten().filter_map(|i| i.type_params.as_deref());
                    if lists.any(|list| list.params.iter().any(|param| param.constraint.is_some())) {
                        self.arguments(part, &env);
                    }
                }
                _ => self.read(part, &env, Place::Part),
            }
        }
        for (name, annotation, at) in parts.properties {
            self.annotated(&name, annotation, at, &env);
        }
    }

    /// Resolves the declared type of alias `name`; whether it is circular.
    fn alias(&mut self, name: &str) -> bool {
        let Some(alias) = self.aliases.get(name).copied() else { return false };
        let open = open(alias);
        let reported = self.done.len();
        let circular =
            self.step(Target::Alias, (alias.id.span, ""), &open, |r| r.read(&alias.type_ann, &open, Place::Whole));
        if circular && self.done.len() > reported && self.done.last().is_some_and(|d| d.1 == alias.id.span) {
            self.report(2456, alias.id.span, format!("Type alias '{}' circularly references itself.", alias.id.sym));
        }
        circular
    }

    /// Reads at once what resolving `ty` needs.
    fn read(&mut self, ty: &'a TsType, env: &Env<'a>, place: Place) {
        self.steps += 1;
        if self.steps >= MAX_STEPS {
            return;
        }
        match ty {
            TsType::TsTypeRef(reference) => self.read_reference(ty, reference, env, place),
            TsType::TsParenthesizedType(inner) => self.read(&inner.type_ann, env, place),
            TsType::TsArrayType(array) => {
                if !self.waits(place, std::iter::once(array.elem_type.as_ref())) {
                    self.read(&array.elem_type, env, place.part());
                    self.arguments_known(ty, env);
                }
            }
            TsType::TsTupleType(tuple) => {
                let variadic = tuple.elem_types.iter().any(is_variadic);
                if variadic || !self.waits(place, tuple.elem_types.iter().map(element_type)) {
                    tuple.elem_types.iter().for_each(|e| self.read(element_type(e), env, place.part()));
                    self.arguments_known(ty, env);
                }
            }
            TsType::TsTypeOperator(operator) => self.read_operator(operator, env, place),
            TsType::TsUnionOrIntersectionType(ty) => {
                self.read_all(joined(ty), env, place.part());
            }
            TsType::TsIndexedAccessType(access) => self.read_access(access, env, place.part()),
            TsType::TsConditionalType(conditional) => self.read_conditional(conditional, env, place.part()),
            TsType::TsInferType(infer) => {
                self.read_all(&infer.type_param.constraint, env, Place::Inside);
            }
            TsType::TsLitType(literal) => {
                if let TsLit::Tpl(template) = &literal.lit {
                    self.read_all(&template.types, env, Place::Inside);
                }
            }
            TsType::TsMappedType(mapped) => self.read_keys(mapped, env),
            TsType::TsTypeQuery(query) => {
                if let TsTypeQueryExpr::TsEntityName(TsEntityName::Ident(name)) = &query.expr_name {
                    self.variable(&name.sym);
                }
            }
            _ => {}
        }
    }

    /// Reads each of `types` at once.
    fn read_all(&mut self, types: impl IntoIterator<Item = &'a Box<TsType>>, env: &Env<'a>, place: Place) {
        for ty in types {
            self.read(ty, env, place);
        }
    }

    fn read_operator(&mut self, operator: &'a TsTypeOperator, env: &Env<'a>, place: Place) {
        match operator.op {
            TsTypeOperatorOp::ReadOnly => self.read(&operator.type_ann, env, place),
            TsTypeOperatorOp::KeyOf => {
                self.read(&operator.type_ann, env, place.part());
                self.members(&operator.type_ann, env);
            }
            TsTypeOperatorOp::Unique => {}
        }
    }

    fn read_access(&mut self, access: &'a TsIndexedAccessType, env: &Env<'a>, place: Place) {
        self.read(&access.obj_type, env, place);
        self.read(&access.index_type, env, place);
        self.check_circular_index(access, env);
        for (ty, env) in self.shapes(&access.obj_type, env) {
            self.read_element(ty, &access.index_type, &env);
        }
    }

    fn read_conditional(&mut self, conditional: &'a TsConditionalType, env: &Env<'a>, place: Place) {
        self.read(&conditional.check_type, env, place);
        self.read(&conditional.extends_type, env, place);
        if let Some(branch) = self.branch(conditional, env) {
            self.read(branch, env, place);
        }
    }

    fn read_reference(&mut self, ty: &'a TsType, reference: &'a TsTypeRef, env: &Env<'a>, place: Place) {
        let Some(name) = plain_name(reference) else { return };
        if lookup(env, name).is_some() {
            return;
        }
        let given = arguments(reference);
        let Some(alias) = self.aliases.get(name).copied() else {
            if given.is_empty() {
                return;
            }
            let library_alias = LIBRARY_ALIASES.contains(&name) && !self.interfaces.contains_key(name);
            if library_alias || !self.waits(place, given.iter().map(AsRef::as_ref)) {
                self.read_all(given, env, place.part());
                self.arguments_known(ty, env);
            }
            return;
        };
        if self.alias(name) {
            return;
        }
        self.read_all(given, env, place.part());
        if let Some(bound) = bind(alias, reference, env) {
            // The type of an instance: what it reads of its type arguments may come back too.
            self.step(Target::Alias, (alias.id.span, "instance"), &bound, |r| {
                r.read(&alias.type_ann, &bound, Place::Whole);
            });
        }
    }

    /// Whether the type arguments of a reference, an array or a tuple in `place` wait until they are used: always
    /// when it is an alias's whole type, and under one when they name an alias.
    fn waits<'t>(&self, place: Place, mut arguments: impl Iterator<Item = &'t TsType>) -> bool {
        match place {
            Place::Whole => true,
            Place::Part => arguments.any(|arg| self.names_alias(arg)),
            Place::Inside => false,
        }
    }

    /// Whether resolving `ty` may resolve an alias.
    fn names_alias(&self, ty: &TsType) -> bool {
        match ty {
            TsType::TsTypeRef(reference) => {
                plain_name(reference).is_some_and(|n| self.aliases.contains_key(n) || LIBRARY_ALIASES.contains(&n))
            }
            TsType::TsTypeQuery(_) => true,
            TsType::TsTypeOperator(operator) => {
                operator.op != TsTypeOperatorOp::Unique && self.names_alias(&operator.type_ann)
            }
            TsType::TsParenthesizedType(inner) => self.names_alias(&inner.type_ann),
            TsType::TsOptionalType(inner) => self.names_alias(&inner.type_ann),
            TsType::TsRestType(inner) => self.names_alias(&inner.type_ann),
            TsType::TsIndexedAccessType(access) => {
                self.names_alias(&access.obj_type) || self.names_alias(&access.index_type)
            }
            TsType::TsUnionOrIntersectionType(ty) => joined(ty).iter().any(|member| self.names_alias(member)),
            TsType::TsConditionalType(c) => {
                [&c.check_type, &c.extends_type, &c.true_type, &c.false_type].iter().any(|ty| self.names_alias(ty))
            }
            _ => false,
        }
    }

    /// The keys of a mapped type, which are resolved with it: TS2313 when they need themselves.
    fn read_keys(&mut self, mapped: &'a TsMappedType, env: &Env<'a>) {
        let Some(keys) = mapped.type_param.constraint.as_deref() else { return };
        let before = self.done.len();
        let circular = self.step(Target::Keys, (keys.span(), ""), env, |r| r.read(keys, env, Place::Inside));
        if circular && self.done.len() > before {
            let name = &mapped.type_param.name.sym;
            self.report(2313, keys.span(), format!("Type parameter '{name}' has a circular constraint."));
        }
    }

    /// The annotation of variable `name`: TS2502 when it needs itself.
    fn variable(&mut self, name: &str) {
        let Some((annotation, at)) = self.variables.get(name).copied() else { return };
        let env = Env::default();
        let before = self.done.len();
        let circular = self.step(Target::Variable, (at, ""), &env, |r| r.read(annotation, &env, Place::Inside));
        if circular && self.done.len() > before {
            self.report_annotation(name, at);
        }
    }

    fn report_annotation(&mut self, name: &str, at: Span) {
        self.report(2502, at, format!("'{name}' is referenced directly or indirectly in its own type annotation."));
    }

    /// Keeps that the type arguments of `ty` were read with it: nothing waits for them.
    fn arguments_known(&mut self, ty: &TsType, env: &Env<'a>) {
        self.done.push((Target::Arguments, ty.span(), String::new(), Arc::clone(env), false));
    }

    /// The type arguments of an array, a tuple or a reference, when its members are used: TS4109 or TS4110 when they
    /// need themselves.
    fn arguments(&mut self, ty: &'a TsType, env: &Env<'a>) {
        let before = self.done.len();
        let circular = self.step(Target::Arguments, (ty.span(), ""), env, |r| match ty {
            TsType::TsArrayType(array) => r.read(&array.elem_type, env, Place::Part),
            TsType::TsTupleType(tuple) => {
                tuple.elem_types.iter().for_each(|e| r.read(element_type(e), env, Place::Part));
            }
            TsType::TsTypeRef(reference) => {
                r.read_all(arguments(reference), env, Place::Part);
            }
            _ => {}
        });
        if !circular || self.done.len() == before {
            return;
        }
        let generic = match ty {
            TsType::TsTypeRef(reference) => plain_name(reference).unwrap_or_default(),
            _ => "Array",
        };
        let (official, message) = if matches!(ty, TsType::TsTupleType(_)) {
            (4110, "Tuple type arguments circularly reference themselves.".to_owned())
        } else {
            (4109, format!("Type arguments for '{generic}' circularly reference themselves."))
        };
        self.report(official, ty.span(), message);
    }

    /// Reads what knowing the members of `ty` needs.
    fn members(&mut self, ty: &'a TsType, env: &Env<'a>) {
        for (shape, env) in self.shapes(ty, env) {
            match shape {
                TsType::TsArrayType(_) | TsType::TsTupleType(_) => self.arguments(shape, &env),
                TsType::TsTypeRef(reference) => {
                    if !arguments(reference).is_empty() {
                        self.arguments(shape, &env);
                    }
                    if let Some(name) = plain_name(reference) {
                        self.bases(name);
                    }
                }
                TsType::TsMappedType(mapped) => {
                    self.read_all(&mapped.name_type, &env, Place::Inside);
                }
                _ => {}
            }
        }
    }

    /// The base types of interface `name`, which its members need.
    fn bases(&mut self, name: &str) {
        let Some(declarations) = self.interfaces.get(name).cloned() else { return };
        let env = Env::default();
        self.step(Target::Bases, (declarations[0].id.span, ""), &env, |r| {
            for clause in declarations.iter().flat_map(|interface| &interface.extends) {
                let given = clause.type_args.iter().flat_map(|args| &args.params);
                given.for_each(|arg| r.read(arg, &env, Place::Inside));
                if let Expr::Ident(base) = clause.expr.as_ref() {
                    r.alias(&base.sym);
                    r.bases(&base.sym);
                }
            }
        });
    }

    /// The types that say what members `ty` has: itself, or what its aliases, its parameters and its parts stand for.
    fn shapes(&mut self, ty: &'a TsType, env: &Env<'a>) -> Vec<(&'a TsType, Env<'a>)> {
        self.steps += 1;
        if self.steps >= MAX_STEPS || self.depth >= MAX_DEPTH {
            return Vec::new();
        }
        self.depth += 1;
        let shapes = self.shapes_of(ty, env);
        self.depth -= 1;
        shapes
    }

    fn shapes_of(&mut self, ty: &'a TsType, env: &Env<'a>) -> Vec<(&'a TsType, Env<'a>)> {
        match ty {
            TsType::TsParenthesizedType(inner) => self.shapes(&inner.type_ann, env),
            TsType::TsTypeOperator(operator) if operator.op == TsTypeOperatorOp::ReadOnly => {
                self.shapes(&operator.type_ann, env)
            }
            TsType::TsTypeRef(reference) => {
                let Some(name) = plain_name(reference) else { return Vec::new() };
                match lookup(env, name).cloned() {
                    Some(Bound::Is(ty, within)) => return self.shapes(ty, &within),
                    Some(_) => return Vec::new(),
                    None => {}
                }
                let Some(alias) = self.aliases.get(name).copied() else { return vec![(ty, Arc::clone(env))] };
                if self.alias(name) || self.stack.iter().any(|s| s.target == Target::Alias && s.at == alias.id.span) {
                    return Vec::new();
                }
                let bound = bind(alias, reference, env).unwrap_or_default();
                self.shapes(&alias.type_ann, &bound)
            }
            TsType::TsUnionOrIntersectionType(ty) => {
                joined(ty).iter().flat_map(|member| self.shapes(member, env)).collect()
            }
            TsType::TsIndexedAccessType(access) => {
                let mut found = Vec::new();
                for (ty, env) in self.shapes(&access.obj_type, env) {
                    for (element, env) in self.elements(ty, &access.index_type, &env) {
                        found.extend(self.shapes(element, &env));
                    }
                }
                found
            }
            TsType::TsConditionalType(conditional) => match self.branch(conditional, env) {
                Some(branch) => self.shapes(branch, env),
                None => Vec::new(),
            },
            TsType::TsTypeQuery(query) => match &query.expr_name {
                TsTypeQueryExpr::TsEntityName(TsEntityName::Ident(name)) => {
                    let annotation = self.variables.get(&*name.sym).map(|(annotation, _)| *annotation);
                    annotation.map(|ty| self.shapes(ty, &Env::default())).unwrap_or_default()
                }
                _ => Vec::new(),
            },
            TsType::TsArrayType(_) | TsType::TsTupleType(_) | TsType::TsTypeLit(_) | TsType::TsMappedType(_) => {
                vec![(ty, Arc::clone(env))]
            }
            _ => Vec::new(),
        }
    }

    /// TS2538 for a circular alias as the index of an object without index signatures: its type is `any`.
    fn check_circular_index(&mut self, access: &'a TsIndexedAccessType, env: &Env<'a>) {
        let TsType::TsTypeRef(index) = access.index_type.as_ref() else { return };
        let Some(name) = plain_name(index).filter(|name| lookup(env, name).is_none()) else { return };
        let Some(alias) = self.aliases.get(name) else { return };
        let at = alias.id.span;
        let circular = self.stack.iter().any(|step| step.at == at && step.circular)
            || self.done.iter().any(|(target, own, .., circular)| *target == Target::Alias && *own == at && *circular);
        let closed = |ty: &TsType| match ty {
            TsType::TsTypeLit(literal) => {
                !literal.members.iter().any(|member| matches!(member, TsTypeElement::TsIndexSignature(_)))
            }
            _ => false,
        };
        if circular && self.shapes(&access.obj_type, env).iter().any(|(ty, _)| closed(ty)) {
            let message = "Type 'any' cannot be used as an index type.".to_owned();
            self.report(2538, access.index_type.span(), message);
        }
    }

    /// Reads the type of what `index` names in `ty`.
    fn read_element(&mut self, ty: &'a TsType, index: &'a TsType, env: &Env<'a>) {
        match ty {
            TsType::TsArrayType(_) | TsType::TsTupleType(_) => self.arguments(ty, env),
            TsType::TsMappedType(mapped) => {
                let keys = mapped.type_param.constraint.as_deref().map(|keys| index_names(keys, env));
                let wanted = index_names(index, env);
                for name in keys.unwrap_or_default().into_iter().filter(|name| wanted.contains(name)) {
                    self.mapped_property(mapped, &name, env);
                }
            }
            TsType::TsTypeRef(reference) if !arguments(reference).is_empty() => {
                self.arguments(ty, env);
                self.read_properties(ty, index, env);
            }
            _ => self.read_properties(ty, index, env),
        }
    }

    /// The type a mapped type gives its property `name`: TS2615 where the type is used when it needs itself.
    fn mapped_property(&mut self, mapped: &'a TsMappedType, name: &str, env: &Env<'a>) {
        let Some(template) = mapped.type_ann.as_deref() else { return };
        let mut inner = env.as_ref().clone();
        inner.push((&mapped.type_param.name.sym, Bound::Key(name.to_owned())));
        let inner: Env<'a> = Arc::new(inner);
        let before = self.done.len();
        let circular =
            self.step(Target::MappedProperty, (mapped.span, name), env, |r| r.read(template, &inner, Place::Inside));
        if circular && self.done.len() > before {
            let message =
                format!("Type of property '{name}' circularly references itself in mapped type '{{ {name}: any; }}'.");
            self.report(2615, self.current, message);
        }
    }

    fn read_properties(&mut self, ty: &'a TsType, index: &'a TsType, env: &Env<'a>) {
        for name in index_names(index, env) {
            for (annotation, at) in self.property(ty, &name) {
                self.annotated(&name, annotation, at, env);
            }
        }
    }

    /// The declared type of property `name`, whose key is at `at`: TS2502 when it needs itself.
    fn annotated(&mut self, name: &str, annotation: &'a TsType, at: Span, env: &Env<'a>) {
        let before = self.done.len();
        let circular = self.step(Target::Property, (at, ""), env, |r| r.read(annotation, env, Place::Part));
        if circular && self.done.len() > before {
            self.report_annotation(name, at);
        }
    }

    /// The annotation of property `name` of a type literal or of an interface of the list, with the place of its key.
    fn property(&self, ty: &'a TsType, name: &str) -> Vec<(&'a TsType, Span)> {
        let members: Vec<&'a TsTypeElement> = match ty {
            TsType::TsTypeLit(literal) => literal.members.iter().collect(),
            TsType::TsTypeRef(reference) => {
                let declarations = plain_name(reference).and_then(|name| self.interfaces.get(name));
                declarations.into_iter().flatten().flat_map(|interface| &interface.body.body).collect()
            }
            _ => Vec::new(),
        };
        let named = |(key, annotation, at): (String, &'a TsType, Span)| (key == name).then_some((annotation, at));
        members.into_iter().filter_map(annotated_property).filter_map(named).collect()
    }

    /// The types of what `index` names in `ty`, with what their parameters stand for.
    fn elements(&mut self, ty: &'a TsType, index: &'a TsType, env: &Env<'a>) -> Vec<(&'a TsType, Env<'a>)> {
        let names = index_names(index, env);
        match ty {
            TsType::TsArrayType(array) => vec![(&array.elem_type, Arc::clone(env))],
            TsType::TsTupleType(tuple) => {
                let chosen = |i: usize| names.is_empty() || names.contains(&i.to_string());
                let elements = tuple.elem_types.iter().enumerate().filter(|(i, _)| chosen(*i));
                elements.map(|(_, e)| (element_type(e), Arc::clone(env))).collect()
            }
            _ => {
                let found: Vec<&'a TsType> =
                    names.iter().flat_map(|name| self.property(ty, name)).map(|(annotation, _)| annotation).collect();
                found.into_iter().map(|annotation| (annotation, Arc::clone(env))).collect()
            }
        }
    }

    /// The branch of a conditional type that is resolved with it: none while its condition names a type parameter.
    fn branch(&mut self, conditional: &'a TsConditionalType, env: &Env<'a>) -> Option<&'a TsType> {
        if !env.is_empty() || self.stack.iter().any(|step| step.circular) {
            return None;
        }
        let extends = self.checker.resolve(&conditional.extends_type);
        // Whether it fits an object type depends on its members.
        if self.checker.is_object_like(extends) {
            self.members(&conditional.check_type, env);
        }
        let check = self.checker.resolve(&conditional.check_type);
        if self.checker.types.mentions_param(check) || self.checker.types.mentions_param(extends) {
            return None;
        }
        let fits = self.checker.assignable(check, extends);
        Some(if fits { &conditional.true_type } else { &conditional.false_type })
    }
}

/// The declarations of a list an alias may name.
#[derive(Default)]
struct Declarations<'a> {
    /// The names of the aliases, in the order of the list.
    names: Vec<&'a str>,
    aliases: HashMap<&'a str, &'a TsTypeAliasDecl>,
    interfaces: HashMap<&'a str, Vec<&'a TsInterfaceDecl>>,
    /// The variables with a type, each with the place of its name.
    variables: HashMap<&'a str, (&'a TsType, Span)>,
}

impl Checker {
    fn declarations_of<'a>(&self, items: &'a [Hoisted<'_>]) -> Declarations<'a> {
        let mut found = Declarations::default();
        for item in items {
            match item {
                Hoisted::Decl(Decl::TsTypeAlias(alias)) if !self.imports_name(&alias.id.sym) => {
                    found.names.push(&alias.id.sym);
                    found.aliases.entry(&*alias.id.sym).or_insert(alias.as_ref());
                }
                Hoisted::Decl(Decl::TsInterface(interface)) => {
                    found.interfaces.entry(&*interface.id.sym).or_default().push(interface.as_ref());
                }
                Hoisted::Decl(Decl::Var(var)) => {
                    for declarator in &var.decls {
                        let Pat::Ident(binding) = &declarator.name else { continue };
                        let Some(annotation) = &binding.type_ann else { continue };
                        found.variables.insert(&*binding.id.sym, (annotation.type_ann.as_ref(), binding.id.span));
                    }
                }
                _ => {}
            }
        }
        found
    }

    /// TS2456 at each alias of a list whose type needs the alias itself, with the errors of what the cycle passes
    /// through, and TS2315 at its references with type arguments: it has no parameters of its own then.
    pub(crate) fn check_circular_aliases(&mut self, items: &[Hoisted<'_>]) {
        let declared = self.declarations_of(items);
        let names = declared.names;
        let mut resolution = Resolution {
            checker: self,
            aliases: declared.aliases,
            interfaces: declared.interfaces,
            variables: declared.variables,
            stack: Vec::new(),
            done: Vec::new(),
            found: Vec::new(),
            current: Span::default(),
            steps: 0,
            depth: 0,
        };
        let mut circular: Vec<&str> = Vec::new();
        for name in &names {
            resolution.current = resolution.aliases[*name].type_ann.span();
            if resolution.alias(name) {
                circular.push(name);
            }
        }
        for name in &names {
            resolution.check_parts(resolution.aliases[*name]);
        }
        let aliases = resolution.aliases;
        let found = resolution.found;
        let mut references = References { names: &circular, found: Vec::new() };
        for alias in aliases.values() {
            references.ts_type(&alias.type_ann);
        }
        for (name, at) in references.found {
            self.report_official(2315, at, format!("Type '{name}' is not generic."));
        }
        for name in circular {
            self.declare_type(name, well_known::ERROR);
            // What was built before names an alias that names itself by its instance.
            if let Some((_, generic)) = self.lookup_generic(name) {
                self.set_generic_body(generic, well_known::ERROR);
            }
        }
        for error in found {
            self.report_numbered(codes::for_official(error.official), error.official, error.at, error.message);
        }
    }
}

/// The parts of a type that are checked on their own.
#[derive(Default)]
struct Parts<'a> {
    types: Vec<&'a TsType>,
    properties: Vec<(String, &'a TsType, Span)>,
}

impl<'a> Visit<'a> for Parts<'a> {
    fn ts_type(&mut self, ty: &'a TsType) {
        let alone = match ty {
            TsType::TsIndexedAccessType(_) | TsType::TsMappedType(_) => true,
            TsType::TsLitType(literal) => matches!(literal.lit, TsLit::Tpl(_)),
            TsType::TsTypeRef(reference) => !arguments(reference).is_empty(),
            _ => false,
        };
        self.types.extend(alone.then_some(ty));
        walk_type(self, ty);
    }

    fn type_element(&mut self, member: &'a TsTypeElement) {
        self.properties.extend(annotated_property(member));
        walk_type_element(self, member);
    }
}

/// The references with type arguments to some names.
struct References<'n> {
    names: &'n [&'n str],
    found: Vec<(String, Span)>,
}

impl<'a> Visit<'a> for References<'_> {
    fn ts_type(&mut self, ty: &'a TsType) {
        if let TsType::TsTypeRef(reference) = ty
            && !arguments(reference).is_empty()
            && let Some(name) = plain_name(reference).filter(|name| self.names.contains(name))
        {
            self.found.push((name.to_owned(), reference.span));
        }
        walk_type(self, ty);
    }
}
