//! What an assignment writes (007 FR-001): the type each target takes, and the targets inside a pattern
//! (`[a, o.p] = v`, `({ a } = v)`), each checked against the piece of the value it receives.

use rtc_swc::ast::{AssignTarget, Expr, Ident, ObjectPatProp, Pat, Prop, PropOrSpread, SimpleAssignTarget};
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::classes::prop_name;
use crate::codes;
use crate::intern::{Access, Property, Type, TypeId, well_known};

impl Checker {
    /// TS2364 at the left side of an assignment that is no variable or property.
    fn report_no_target(&mut self, at: Span) -> TypeId {
        let message = "The left-hand side of an assignment expression must be a variable or a property access.";
        self.report_official(2364, at, message.to_owned());
        well_known::ERROR
    }

    /// The type an assignment's target holds, with what writing it reports.
    pub(crate) fn assign_target(&mut self, left: &AssignTarget) -> TypeId {
        let AssignTarget::Simple(target) = left else { return well_known::ERROR };
        match target {
            SimpleAssignTarget::Ident(binding) => self.assign_name(&binding.id),
            SimpleAssignTarget::Member(member) => self.assign_member(member),
            SimpleAssignTarget::TsSatisfies(satisfies) => self.assign_satisfies(satisfies),
            SimpleAssignTarget::Paren(paren) => self.assign_expression(&paren.expr, paren.span),
            SimpleAssignTarget::TsNonNull(value) => self.assign_non_null(&value.expr, value.span),
            SimpleAssignTarget::TsAs(assertion) => self.check_expr(&Expr::TsAs(assertion.clone()), None),
            // `f<T> = v` assigns to no variable or property (TS2364); `f` is read.
            SimpleAssignTarget::TsInstantiation(instantiation) => {
                self.check_expr(&instantiation.expr, None);
                self.report_no_target(instantiation.span)
            }
            SimpleAssignTarget::SuperProp(prop) => self.super_member(prop),
            _ => well_known::ERROR,
        }
    }

    /// The type the target `expr`, written at `at`, holds.
    fn assign_expression(&mut self, expr: &Expr, at: Span) -> TypeId {
        match crate::flow::unparenthesized(expr) {
            Expr::Ident(ident) => self.assign_name(ident),
            Expr::Member(member) => self.assign_member(member),
            Expr::TsSatisfies(satisfies) => self.assign_satisfies(satisfies),
            Expr::TsNonNull(value) => self.assign_non_null(&value.expr, value.span),
            Expr::SuperProp(prop) => self.super_member(prop),
            Expr::Invalid(_) => well_known::ERROR,
            value => {
                let ty = self.check_expr(value, None);
                if matches!(value, Expr::TsAs(_) | Expr::TsTypeAssertion(_)) { ty } else { self.report_no_target(at) }
            }
        }
    }

    /// `target! = v`: the target takes no `null` nor `undefined`.
    fn assign_non_null(&mut self, target: &Expr, at: Span) -> TypeId {
        let ty = self.assign_expression(target, at);
        self.non_null(ty)
    }

    /// Assigns a value of type `ty` to the target `expr` of a pattern: TS2322 at the target when it does not fit.
    pub(crate) fn assign_piece(&mut self, expr: &Expr, ty: TypeId) {
        let target = self.assign_expression(expr, expr.span());
        self.check_piece(ty, target, expr.span());
        if let Expr::Member(member) = crate::flow::unparenthesized(expr)
            && let Some(symbol) = self.narrowed_path(member)
        {
            self.narrow_assigned(symbol, ty);
        }
    }

    /// Assigns a value of type `ty` to a name of a pattern, which holds it from here on.
    pub(crate) fn assign_piece_to_name(&mut self, ident: &Ident, ty: TypeId) {
        let target = self.assign_name(ident);
        self.check_piece(ty, target, ident.span);
        if let Some(index) = self.lookup(&ident.sym) {
            self.forget_paths(index);
            self.mark_assigned(index);
            self.narrow_assigned(index, ty);
        }
    }

    fn check_piece(&mut self, ty: TypeId, target: TypeId, at: Span) {
        if !self.assignable(ty, target) {
            let message = self.not_assignable(ty, target, false);
            self.report(codes::NOT_ASSIGNABLE, at, message);
        }
    }

    /// Assigns the names and members of `pattern` from a value of type `ty`.
    pub(crate) fn assign_pattern(&mut self, pattern: &Pat, ty: TypeId) {
        let outer = std::mem::replace(&mut self.declared.pattern, crate::patterns::PatternUse::Assigns);
        self.bind_pattern(pattern, ty, None);
        self.declared.pattern = outer;
    }

    /// The type of the value an unannotated pattern destructures. A literal is read through its pattern, as in the
    /// official compiler: an array literal without holes or spreads is a tuple of its widened elements (`let [a] =
    /// [1]` gives `a` the type `number`, not `number | undefined`), and what the pattern has a default for may be
    /// missing.
    pub(crate) fn destructured_init(&mut self, pattern: &Pat, init: &Expr) -> TypeId {
        let ty = self.check_expr(init, None);
        let read = self.read_through(pattern, init, ty);
        if read != ty {
            self.ir.expression(self.file, init, read);
        }
        read
    }

    /// The type of `init`, already checked to have type `ty`, read through `pattern`.
    fn read_through(&mut self, pattern: &Pat, init: &Expr, ty: TypeId) -> TypeId {
        match (pattern, init) {
            (Pat::Assign(assign), _) => self.read_through(&assign.left, init, ty),
            (Pat::Array(pattern), Expr::Array(array))
                if array.elems.iter().all(|e| e.as_ref().is_some_and(|e| e.spread.is_none())) =>
            {
                let mut elements = Vec::new();
                for (i, element) in array.elems.iter().flatten().enumerate() {
                    let own = self.ir.type_of(self.file, &element.expr).unwrap_or(well_known::ERROR);
                    let own = self.types.widen(own);
                    elements.push(match pattern.elems.get(i) {
                        Some(Some(piece)) => self.read_through(piece, &element.expr, own),
                        _ => own,
                    });
                }
                let defaults = pattern.elems.iter().skip(elements.len());
                let missing = defaults.take_while(|piece| matches!(piece, None | Some(Pat::Assign(_)))).count();
                elements.extend(std::iter::repeat_n(well_known::UNDEFINED, missing));
                self.types.intern(Type::Tuple { elements, readonly: false })
            }
            (Pat::Object(pattern), Expr::Object(object)) => self.read_object_through(pattern, object, ty),
            _ => ty,
        }
    }

    fn read_object_through(
        &mut self,
        pattern: &rtc_swc::ast::ObjectPat,
        object: &rtc_swc::ast::ObjectLit,
        ty: TypeId,
    ) -> TypeId {
        if !matches!(self.types.get(ty), Type::Object { calls, .. } if calls.is_empty()) {
            return ty;
        }
        let mut properties = self.types.declared_properties(ty);
        for prop in &pattern.props {
            let (name, piece, default) = match prop {
                ObjectPatProp::KeyValue(kv) => {
                    (prop_name(&kv.key), Some(kv.value.as_ref()), matches!(kv.value.as_ref(), Pat::Assign(_)))
                }
                ObjectPatProp::Assign(assign) => (Some(assign.key.sym.to_string()), None, assign.value.is_some()),
                ObjectPatProp::Rest(_) => continue,
            };
            let Some(name) = name else { continue };
            if let Some(property) = properties.iter_mut().find(|p| p.name == name) {
                if let (Some(piece), Some(value)) = (piece, value_of(object, &name)) {
                    property.ty = self.read_through(piece, value, property.ty);
                }
            } else if default {
                let ty = well_known::UNDEFINED;
                properties.push(Property { name, ty, optional: false, readonly: false, access: Access::Public });
            }
        }
        self.types.object(properties, Vec::new())
    }

    /// The literal type of what `expr` gives, widened when `expr` writes the literal itself.
    pub(crate) fn widened_value(&mut self, expr: &Expr, ty: TypeId) -> TypeId {
        if self.widens(expr) { self.types.widen(ty) } else { ty }
    }

    /// Whether the literal type of an expression widens where a type is inferred from it: one the expression writes
    /// does, or a `const` without an annotation holds; one a property, an assertion, an annotated name or a declared
    /// return type gives stays.
    pub(crate) fn widens(&mut self, expr: &Expr) -> bool {
        match expr {
            Expr::Paren(paren) => self.widens(&paren.expr),
            Expr::Cond(cond) => self.widens(&cond.cons) || self.widens(&cond.alt),
            Expr::Ident(name) => self
                .lookup(&name.sym)
                .map(|s| self.symbols[s].alias.unwrap_or(s))
                .is_none_or(|s| self.declared.widening_consts.contains(&s)),
            Expr::Member(_) | Expr::TsAs(_) | Expr::TsTypeAssertion(_) | Expr::TsConstAssertion(_) => false,
            // What a type parameter alone takes from a literal argument is still that literal.
            Expr::Call(call) => {
                let rtc_swc::ast::Callee::Expr(callee) = &call.callee else { return true };
                let callee = self.ir.type_of(self.file, callee);
                let signature = callee.and_then(|ty| self.first_signature(ty));
                signature.is_none_or(|s| matches!(self.types.get(s.ret), Type::Param(_)))
            }
            _ => true,
        }
    }
}

/// The value an object literal writes for the property `name`.
fn value_of<'a>(object: &'a rtc_swc::ast::ObjectLit, name: &str) -> Option<&'a Expr> {
    object.props.iter().rev().find_map(|prop| match prop {
        PropOrSpread::Prop(prop) => match prop.as_ref() {
            Prop::KeyValue(kv) if prop_name(&kv.key).as_deref() == Some(name) => Some(kv.value.as_ref()),
            _ => None,
        },
        PropOrSpread::Spread(_) => None,
    })
}
