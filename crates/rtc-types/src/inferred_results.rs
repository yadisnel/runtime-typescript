//! What a function without an annotation gives, from the values that its body returns and yields.

use rtc_swc::ast::Expr;

use crate::binder::{Checker, ResultLiterals, ReturnContext};
use crate::check_decl::Body;
use crate::intern::{Type, TypeId, well_known};
use crate::lib_types::FunctionKind;

/// A value that a function returns or yields.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GivenValue {
    /// Its type, with its literals.
    pub ty: TypeId,
    /// Its type when the function gives one literal alone.
    pub widened: TypeId,
    /// Whether no annotation says its literals.
    pub is_fresh: bool,
}

impl GivenValue {
    /// A value of a type that something declares.
    pub(crate) fn of(ty: TypeId) -> Self {
        Self { ty, widened: ty, is_fresh: false }
    }
}

impl Checker {
    /// The value `expr`, of type `ty`, of a function: its literals never widen when they are `kept`.
    pub(crate) fn given_value(&mut self, expr: &Expr, ty: TypeId, kept: bool) -> GivenValue {
        let wide = self.widen_value(expr, ty);
        let widened = if kept { ty } else { self.enum_named_by(expr, wide) };
        GivenValue { ty, widened, is_fresh: wide != ty }
    }

    /// The enum of `ty` when `expr` names its member; `ty` for any other value.
    fn enum_named_by(&mut self, expr: &Expr, ty: TypeId) -> TypeId {
        let Type::EnumMember { enum_id, .. } = *self.types.get(ty) else { return ty };
        let Expr::Member(member) = crate::flow::unparenthesized(expr) else { return ty };
        let object = self.ir.type_of(self.file, &member.obj);
        if object.is_none() || object != self.enum_objects.get(&enum_id).copied() {
            return ty;
        }
        self.enum_with(enum_id).unwrap_or(ty)
    }

    /// The value that a function without an annotation returns: its literals stay where the context expects them. The only
    /// value it returns may give it a predicate.
    pub(crate) fn undeclared_result(&mut self, expr: &Expr, kind: FunctionKind, is_only: bool) -> GivenValue {
        let (expected, literals) = self.returns.last().map(|r| (r.expected, r.literals)).unwrap_or_default();
        let ty = self.check_returning(|c| c.check_expr(expr, expected));
        if is_only {
            self.refine_parameter(expr, ty);
        }
        let ty = if kind.is_async { self.awaited(ty) } else { ty };
        let kept =
            literals == ResultLiterals::AsExpected && expected.is_some_and(|expected| self.context_keeps(expected, ty));
        self.given_value(expr, ty, kept)
    }

    /// The type of all of `values`, and whether it has literals that no annotation says. The literals stay, except the one
    /// of a function that gives no other value.
    fn given_type(&mut self, values: &[GivenValue]) -> (TypeId, bool) {
        let types: Vec<TypeId> = values.iter().map(|value| value.ty).collect();
        let all = self.types.union(&types);
        if all != well_known::BOOLEAN && self.types.members(all).len() == 1 {
            let widened: Vec<TypeId> = values.iter().map(|value| value.widened).collect();
            return (self.types.union(&widened), false);
        }
        (all, values.iter().any(|value| value.is_fresh))
    }

    /// The result of a function whose body is the expression `value`, and whether it has literals that no annotation says.
    pub(crate) fn expression_return(&mut self, value: GivenValue, context: &ReturnContext) -> (TypeId, bool) {
        let (ty, is_fresh) = self.given_type(&[value]);
        let ty = self.returned_as(ty, context.expected);
        (self.inferred_return(context.kind, ty, (well_known::NEVER, None)), is_fresh)
    }

    /// The result that a block without an annotation gives its function: the union of what it returns, `void` without a
    /// value, and `never` for a function expression with no `return` whose end is never reached. Also whether it has
    /// literals that no annotation says.
    pub(crate) fn block_return(
        &mut self,
        body: Option<Body<'_>>,
        context: &ReturnContext,
        ends: bool,
    ) -> (TypeId, bool) {
        let kind = context.kind;
        let unreachable_end = matches!(body, Some(Body::Block(_))) && !ends;
        let never = kind.is_expression && unreachable_end && !context.has_return;
        // One without a value gives `undefined` where the context takes it.
        let takes_nothing = |ty: TypeId| self.types.members(ty).contains(&well_known::UNDEFINED);
        let nothing = match (never, context.expected.is_some_and(takes_nothing)) {
            (true, _) => well_known::NEVER,
            (false, true) => well_known::UNDEFINED,
            (false, false) => well_known::VOID,
        };
        // A function that returns values also returns `undefined` at a `return` without one, and at its end.
        let mut returned = context.returned.clone();
        if !returned.is_empty() && (!unreachable_end || context.returns_nothing) {
            returned.push(GivenValue::of(well_known::UNDEFINED));
        }
        let (returned, is_returned_fresh) =
            if returned.is_empty() { (nothing, false) } else { self.given_type(&returned) };
        let returned = if kind.is_generator { returned } else { self.returned_as(returned, context.expected) };
        let (yielded, is_yielded_fresh) = self.given_type(&context.yielded);
        let sent = match context.asked.as_slice() {
            [] => context.expected_sent,
            asked => Some(self.types.intersect(asked)),
        };
        (self.inferred_return(kind, returned, (yielded, sent)), is_returned_fresh || is_yielded_fresh)
    }
}
