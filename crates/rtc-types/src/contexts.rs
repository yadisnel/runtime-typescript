//! The types a context gives where no annotation does: the parts of a comma expression, and the
//! parameters of a function called where it is written.

use rtc_swc::ast::{Expr, ExprOrSpread, Lit, Pat, SeqExpr, UnaryOp};
use rtc_swc::common::Spanned;

use crate::binder::Checker;
use crate::intern::{Parameter, Signature, Type, TypeId, well_known};
use crate::spread_tuples::spread_kinds;
use crate::tuples::TupleShape;

/// Whether evaluating an expression does nothing but give its value, as the official compiler judges it for the
/// comma operator: literals, names, functions and classes, and operators over them that assign nothing.
fn is_free_of_effects(expr: &Expr) -> bool {
    match crate::flow::unparenthesized(expr) {
        Expr::Ident(_)
        | Expr::Lit(Lit::Str(_) | Lit::Num(_) | Lit::BigInt(_) | Lit::Bool(_) | Lit::Null(_) | Lit::Regex(_))
        | Expr::Tpl(_)
        | Expr::TaggedTpl(_)
        | Expr::Fn(_)
        | Expr::Class(_)
        | Expr::Arrow(_)
        | Expr::Array(_)
        | Expr::Object(_)
        | Expr::TsNonNull(_)
        | Expr::JSXElement(_) => true,
        Expr::Cond(cond) => is_free_of_effects(&cond.cons) && is_free_of_effects(&cond.alt),
        Expr::Bin(binary) => is_free_of_effects(&binary.left) && is_free_of_effects(&binary.right),
        Expr::Unary(unary) => {
            matches!(unary.op, UnaryOp::Bang | UnaryOp::Plus | UnaryOp::Minus | UnaryOp::Tilde | UnaryOp::TypeOf)
        }
        _ => false,
    }
}

/// What a context expects of an array literal.
#[derive(Clone, Debug, Default)]
pub(crate) struct ArrayContext {
    /// The elements of a tuple, when it expects one.
    pub tuple: Option<(Vec<TypeId>, TupleShape)>,
    /// The type of any element, when it expects an array or an iterable.
    pub element: Option<TypeId>,
}

impl ArrayContext {
    /// What it expects of the element at `index`.
    pub fn at(&self, index: usize) -> Option<TypeId> {
        let of_tuple =
            self.tuple.as_ref().and_then(|(elements, shape)| Some(elements[shape.position(elements.len(), index)?]));
        of_tuple.or(self.element)
    }
}

impl Checker {
    /// The places that the object type `ty` names from `0` on, which make an array literal a tuple there.
    fn named_places(&self, ty: TypeId) -> Vec<TypeId> {
        (0_usize..).map_while(|place| self.own_property(ty, &place.to_string())).collect()
    }

    /// What a context of type `expected` expects of an array literal: the first tuple among its members, or else the
    /// element of the first array, iterable or type with an index signature of numbers.
    pub(crate) fn array_context(&mut self, expected: TypeId) -> ArrayContext {
        let mut context = ArrayContext::default();
        for member in self.context_members(expected) {
            match self.types.get(member).clone() {
                Type::Tuple { elements, shape, .. } if context.tuple.is_none() => {
                    context.tuple = Some((elements, shape));
                }
                Type::Array { element, .. } => context.element = context.element.or(Some(element)),
                Type::Utility { name, args } if spread_kinds(&name).is_some() => {
                    context.element = context.element.or_else(|| self.written_in_spread(&name, &args));
                }
                _ if context.element.is_none() && member != well_known::ERROR => {
                    let indexed = self.own_property(member, crate::intern::NUMBER_INDEX_KEY);
                    context.element = self.iterated(member).or(indexed);
                }
                _ => {}
            }
            let places = self.named_places(member);
            if context.tuple.is_none() && !places.is_empty() {
                context.tuple = Some((places, TupleShape::default()));
            }
        }
        context
    }

    /// The members of a type a context gives, aliases opened and a type parameter read as its constraint.
    pub(crate) fn context_members(&mut self, expected: TypeId) -> Vec<TypeId> {
        let mut members = Vec::new();
        for member in self.types.members(expected) {
            let opened = self.unaliased(member);
            let opened = match self.types.get(opened) {
                Type::Instance { generic, .. } if !self.library_generics.values().any(|g| g == generic) => {
                    self.types.expand(opened)
                }
                Type::Param(param) => self.types.constraint(*param).filter(|c| *c != opened).unwrap_or(opened),
                _ => opened,
            };
            members.extend(self.types.members(opened));
        }
        members
    }

    /// Whether a value of the literal type `ty` keeps it where `context` is expected: the context has literals of that
    /// primitive, or it is a type parameter whose constraint is of primitives.
    pub(crate) fn context_keeps(&mut self, context: TypeId, ty: TypeId) -> bool {
        let literals: Vec<TypeId> = self.types.members(ty);
        let kinds: Vec<TypeId> = literals
            .into_iter()
            .map(|m| (m, self.types.widen(m)))
            .filter(|(m, kind)| m != kind)
            .map(|(_, k)| k)
            .collect();
        if kinds.is_empty() {
            return false;
        }
        let context = self.types.expand(context);
        self.types.members(context).into_iter().any(|member| match self.types.get(member) {
            Type::Param(param) => self.types.constraint(*param).is_some_and(|c| self.keeps_literals(c)),
            Type::Template { .. } => kinds.contains(&well_known::STRING),
            // The keys of a type parameter keep a text, and not a number, as in the official compiler.
            Type::Utility { name, .. } if name == crate::type_ops::KEYOF => kinds.contains(&well_known::STRING),
            Type::StringLiteral(_) | Type::NumberLiteral(_) | Type::BigIntLiteral(_) | Type::BooleanLiteral(_) => {
                kinds.contains(&self.types.widen(member))
            }
            // A member of an enum is a literal too, that of its value.
            Type::EnumMember { value, .. } => {
                let value = *value;
                kinds.contains(&self.types.widen(value))
            }
            _ => false,
        })
    }

    /// The type a parameter of a generic signature gives its argument as a context before anything is inferred: a type
    /// parameter stands for its constraint, or for nothing, except one that keeps the literals given for it, which
    /// stands for itself. None when nothing of it is known.
    pub(crate) fn open_context(&mut self, param: TypeId, type_params: &[u32]) -> Option<TypeId> {
        let map: Vec<(u32, TypeId)> = type_params
            .iter()
            .filter_map(|p| {
                let known = self
                    .types
                    .constraint(*p)
                    .filter(|c| !self.types.mentions_param(*c) || self.types.is_same_for_any_key(*c, type_params));
                let itself = known.is_some_and(|c| self.keeps_literals(c));
                (!itself).then_some((*p, known.unwrap_or(well_known::ERROR)))
            })
            .collect();
        let context = self.types.substitute(param, &map);
        (context != well_known::ERROR).then_some(context)
    }

    /// `a, b, c`: the value of the last part, which the context types; TS2695 at the first when evaluating it does
    /// nothing, except in `(0, object.method)` and `(0, eval)`, which call without a receiver.
    pub(crate) fn sequence(&mut self, seq: &SeqExpr, expected: Option<TypeId>) -> TypeId {
        let last = seq.exprs.len().saturating_sub(1);
        if let [first, second, ..] = seq.exprs.as_slice() {
            let zero = matches!(first.as_ref(), Expr::Lit(Lit::Num(n)) if n.value == 0.0);
            let callee = match second.as_ref() {
                Expr::Member(_) => true,
                Expr::Ident(name) => &*name.sym == "eval",
                _ => false,
            };
            let indirect = seq.exprs.len() == 2 && zero && callee;
            if is_free_of_effects(first) && !indirect {
                let message = "Left side of comma operator is unused and has no side effects.".to_owned();
                self.report_official(2695, first.span(), message);
            }
        }
        let mut ty = well_known::UNDEFINED;
        for (i, part) in seq.exprs.iter().enumerate() {
            ty = self.check_expr(part, if i == last { expected } else { None });
        }
        ty
    }

    /// The signature a context of type `ty` gives a function with `required` parameters: a union gives the one all its
    /// functions share, whatever else it holds; of several overloads, the only one that passes that many arguments.
    pub(crate) fn contextual_signature(&mut self, ty: TypeId, required: usize) -> Option<Signature> {
        let ty = self.types.expand(ty);
        if let Type::Union(members) = self.types.get(ty).clone() {
            let found: Vec<Signature> =
                members.into_iter().filter_map(|m| self.contextual_signature(m, required)).collect();
            let first = found.first()?.clone();
            let types = |s: &Signature| s.params.iter().map(|p| (p.ty, p.rest)).collect::<Vec<_>>();
            if found.iter().any(|s| types(s) != types(&first)) {
                return None;
            }
            let rets: Vec<TypeId> = found.iter().map(|s| s.ret).collect();
            return Some(Signature { ret: self.types.union(&rets), ..first });
        }
        let callee = self.apparent_callee(ty);
        let Type::Object { calls, .. } = self.types.get(callee) else { return None };
        let calls = calls.clone();
        let takes = |c: &Signature| self.types.spread_params(c).max_args().is_none_or(|max| max >= required);
        let wide: Vec<Signature> = calls.into_iter().filter(takes).collect();
        let (first, others) = wide.split_first()?;
        others.iter().try_fold(first.clone(), |all, other| self.either_signature(&all, other))
    }

    /// The context two overloads give a function: each parameter takes what either passes. Overloads with type
    /// parameters or rest parameters give none.
    fn either_signature(&mut self, one: &Signature, other: &Signature) -> Option<Signature> {
        let generic = !one.type_params.is_empty() || !other.type_params.is_empty();
        if generic || one.params.iter().chain(&other.params).any(|p| p.rest) {
            return None;
        }
        let (long, short) = if one.params.len() < other.params.len() { (other, one) } else { (one, other) };
        let params = long
            .params
            .iter()
            .enumerate()
            .map(|(i, param)| match short.params.get(i) {
                Some(shared) => Parameter {
                    ty: self.types.union(&[param.ty, shared.ty]),
                    optional: param.optional || shared.optional,
                    ..param.clone()
                },
                None => param.clone(),
            })
            .collect();
        // What it must return is a value of both return types, which each overload checks.
        Some(Signature::new(params, well_known::ERROR))
    }

    /// The signature the arguments of a function called where it is written give it (`(x => x)(1)`): each parameter
    /// takes its argument's type, widened; one without an argument may be left out.
    pub(crate) fn immediate_signature(&mut self, callee: &Expr, args: &[ExprOrSpread]) -> Option<Signature> {
        let pats = function_patterns(callee)?;
        if args.iter().any(|a| a.spread.is_some()) {
            return None;
        }
        let parameter = |ty: TypeId, optional: bool| Parameter { name: "arg".to_owned(), ty, optional, rest: false };
        let mut params = Vec::new();
        for (at, arg) in args.iter().enumerate() {
            // A parameter with its type written takes nothing from its argument, which is read with that type later.
            let is_written = pats.get(at).is_some_and(|pat| !crate::generics::untyped(pat));
            let ty = if is_written { well_known::ERROR } else { self.check_expr(&arg.expr, None) };
            params.push(parameter(self.types.widen(ty), false));
        }
        // A pattern without an argument destructures an object with nothing in it, and a name without one is `undefined`.
        for pat in pats.iter().skip(args.len()) {
            let ty = match pat {
                Pat::Object(_) | Pat::Array(_) => self.empty_object(),
                Pat::Ident(_) => well_known::UNDEFINED,
                _ => well_known::ERROR,
            };
            params.push(parameter(ty, true));
        }
        Some(Signature::new(params, well_known::ERROR))
    }

    /// The type of the callee of a call: a function called where it is written takes its parameters' types from the
    /// arguments, may be called without those it does not annotate, and returns what the call is `expected` to give.
    pub(crate) fn callee_type(&mut self, callee: &Expr, args: &[ExprOrSpread], expected: Option<TypeId>) -> TypeId {
        let context = self.immediate_signature(callee, args);
        // Its body runs here, unlike that of a function called later.
        self.declared.immediate = function_patterns(callee).is_some();
        let Some(mut context) = context else { return self.check_expr(callee, None) };
        context.ret = expected.unwrap_or(context.ret);
        let function = Type::Object { properties: Vec::new(), calls: vec![context] };
        let expected = self.types.intern(function);
        let ty = self.check_expr(callee, Some(expected));
        let Type::Object { properties, calls } = self.types.get(ty).clone() else { return ty };
        let annotated = annotated_parameters(callee);
        let calls = calls
            .into_iter()
            .map(|mut call| {
                for (i, param) in call.params.iter_mut().enumerate().skip(args.len()) {
                    param.optional |= !annotated.get(i).copied().unwrap_or(true);
                }
                call
            })
            .collect();
        self.types.intern(Type::Object { properties, calls })
    }
}

/// The parameters of a function expression; none for another expression.
fn function_patterns(expr: &Expr) -> Option<Vec<&Pat>> {
    match crate::flow::unparenthesized(expr) {
        Expr::Arrow(arrow) => Some(arrow.params.iter().collect()),
        Expr::Fn(function) => Some(function.function.params.iter().map(|p| &p.pat).collect()),
        _ => None,
    }
}

/// Which parameters of a function expression have a type of their own or are rest parameters.
fn annotated_parameters(callee: &Expr) -> Vec<bool> {
    function_patterns(callee)
        .unwrap_or_default()
        .into_iter()
        .map(|pat| matches!(pat, Pat::Rest(_)) || !crate::generics::untyped(pat))
        .collect()
}
