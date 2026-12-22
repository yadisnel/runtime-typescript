//! Standard decorators (007 T019, FR-001, FR-012): a decorator is called with what it decorates and a context, whose
//! types come with the library's declarations. The checker holds what it decorates against the decorator's first
//! parameter (TS1238 for a class, TS1241 for a method or an accessor, TS1240 for a field) and, for a field, what the
//! initializer it returns produces against the field's type (TS1270).

use rtc_swc::ast::{Class, ClassMember, Decorator, MethodKind};
use rtc_swc::common::Spanned;

use crate::binder::Checker;
use crate::classes::prop_name;
use crate::intern::{Type, TypeId, well_known};

/// What a decorator decorates.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    Class,
    Method,
    Field,
}

impl Checker {
    /// The decorators of a class and of its members.
    pub(crate) fn check_decorators(&mut self, id: u32, class: &Class) {
        let info = self.classes[id as usize].clone();
        for decorator in &class.decorators {
            self.check_decorator(decorator, info.value, Target::Class, None);
        }
        for member in &class.body {
            let (decorators, name, is_static, target) = match member {
                ClassMember::Method(m) => (&m.function.decorators, prop_name(&m.key), m.is_static, Target::Method),
                ClassMember::ClassProp(p) => (&p.decorators, prop_name(&p.key), p.is_static, Target::Field),
                ClassMember::AutoAccessor(a) => (&a.decorators, None, a.is_static, Target::Field),
                _ => continue,
            };
            if decorators.is_empty() {
                continue;
            }
            let owner = if is_static { info.value } else { info.instance };
            let decorated = name.and_then(|n| self.property(owner, &n));
            let kind = match member {
                ClassMember::Method(m) if m.kind != MethodKind::Method => Target::Method,
                _ => target,
            };
            for decorator in decorators {
                self.check_decorator(decorator, decorated.unwrap_or(well_known::ERROR), kind, decorated);
            }
        }
    }

    fn check_decorator(&mut self, decorator: &Decorator, decorated: TypeId, target: Target, field: Option<TypeId>) {
        let ty = self.check_in_context(&decorator.expr);
        let (official, what) = match target {
            Target::Class => (1238, "class"),
            Target::Method => (1241, "method"),
            Target::Field => (1240, "property"),
        };
        let unresolved = format!("Unable to resolve signature of {what} decorator when called as an expression.");
        let Some(signature) = self.first_signature(ty) else {
            if ty != well_known::ERROR && ty != well_known::UNKNOWN {
                self.report_official(official, decorator.expr.span(), unresolved);
            }
            return;
        };
        if signature.params.is_empty() {
            let name = crate::check_expr::entity_name(&decorator.expr).unwrap_or_default();
            let message = format!(
                "'{name}' accepts too few arguments to be used as a decorator here. Did you mean to call it first and write '@{name}()'?"
            );
            self.report_official(1329, decorator.span, message);
            return;
        }
        let given = if target == Target::Field { well_known::UNDEFINED } else { decorated };
        let first = signature.params.first().map_or(well_known::UNKNOWN, |p| p.ty);
        if !signature.type_params.is_empty() || first == well_known::ERROR {
            return;
        }
        if !self.assignable(given, first) {
            self.report_official(official, decorator.expr.span(), unresolved);
            return;
        }
        // A field decorator returns nothing or an initializer, which must produce a value of the field's type.
        if target == Target::Field
            && let Some(field) = field
            && !matches!(self.types.get(signature.ret), Type::Void | Type::Undefined | Type::Error)
        {
            let fits = self.first_signature(signature.ret).is_some_and(|initializer| {
                initializer.ret == well_known::ERROR || self.assignable(initializer.ret, field)
            });
            if !fits {
                let (shown, wanted) = (self.types.display(signature.ret), self.types.display(field));
                let message = format!(
                    "Decorator function return type '{shown}' is not assignable to type 'void | ((value: {wanted}) => {wanted})'."
                );
                self.report_official(1270, decorator.expr.span(), message);
            }
        }
    }
}
