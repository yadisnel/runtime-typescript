//! Standard decorators (007 T019, FR-001, FR-012): a decorator is called with what it decorates and a context, whose
//! types come with the library's declarations. The checker holds what it decorates against the decorator's first
//! parameter (TS1238 for a class, TS1241 for a method, a getter or a setter, TS1240 for a field or an accessor) and,
//! for a field, what the initializer it returns produces against the field's type (TS1270).

use rtc_swc::ast::{Class, ClassMember, Decorator, Expr, Key, MethodKind, PrivateName};
use rtc_swc::common::Spanned;

use crate::binder::Checker;
use crate::classes::prop_name;
use crate::intern::{Parameter, Property, Signature, Type, TypeId, well_known};

/// The kind of what a decorator decorates.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    Class,
    Method,
    Getter,
    Setter,
    Accessor,
    Field,
}

impl Target {
    fn of_method(kind: MethodKind) -> Self {
        match kind {
            MethodKind::Method => Self::Method,
            MethodKind::Getter => Self::Getter,
            MethodKind::Setter => Self::Setter,
        }
    }

    /// The type of the library that describes it to the decorator.
    fn context(self) -> &'static str {
        match self {
            Self::Class => "ClassDecoratorContext",
            Self::Method => "ClassMethodDecoratorContext",
            Self::Getter => "ClassGetterDecoratorContext",
            Self::Setter => "ClassSetterDecoratorContext",
            Self::Accessor => "ClassAccessorDecoratorContext",
            Self::Field => "ClassFieldDecoratorContext",
        }
    }
}

/// What a decorator decorates.
struct Decorated {
    target: Target,
    /// The class, or its instance, that has the member; the class itself for one of a class.
    owner: TypeId,
    /// The type of the member as a property, `None` when it is not known.
    ty: Option<TypeId>,
    /// The name, whether it is private and whether it is static, for a member.
    member: Option<(String, bool, bool)>,
}

/// The decorators of a member, its name, whether it is static and its kind.
fn decorated_member(member: &ClassMember) -> Option<(&[Decorator], Option<String>, bool, Target)> {
    let private = |key: &PrivateName| Some(format!("#{}", key.name));
    Some(match member {
        ClassMember::Method(m) => (&m.function.decorators, prop_name(&m.key), m.is_static, Target::of_method(m.kind)),
        ClassMember::PrivateMethod(m) => {
            (&m.function.decorators, private(&m.key), m.is_static, Target::of_method(m.kind))
        }
        ClassMember::ClassProp(p) => (&p.decorators, prop_name(&p.key), p.is_static, Target::Field),
        ClassMember::PrivateProp(p) => (&p.decorators, private(&p.key), p.is_static, Target::Field),
        ClassMember::AutoAccessor(a) => {
            let name = match &a.key {
                Key::Public(key) => prop_name(key),
                Key::Private(key) => private(key),
            };
            (&a.decorators, name, a.is_static, Target::Accessor)
        }
        _ => return None,
    })
}

impl Checker {
    /// The decorators of a class and of its members.
    pub(crate) fn check_decorators(&mut self, id: u32, class: &Class) {
        let info = self.classes[id as usize].clone();
        let whole = Decorated { target: Target::Class, owner: info.value, ty: Some(info.value), member: None };
        for decorator in &class.decorators {
            self.check_decorator(decorator, &whole);
        }
        for member in &class.body {
            let Some((decorators, name, is_static, target)) = decorated_member(member) else { continue };
            if decorators.is_empty() {
                continue;
            }
            let owner = if is_static { info.value } else { info.instance };
            let ty = name.as_ref().and_then(|name| self.property(owner, name));
            let member = name.map(|name| (name.clone(), name.starts_with('#'), is_static));
            let decorated = Decorated { target, owner, ty, member };
            for decorator in decorators {
                self.check_decorator(decorator, &decorated);
            }
        }
    }

    /// The function type with the parameters `params` that returns `ret`.
    fn plain_function(&mut self, params: &[(&str, TypeId)], ret: TypeId) -> TypeId {
        let params = params
            .iter()
            .map(|(name, ty)| Parameter { name: (*name).to_owned(), ty: *ty, optional: false, rest: false })
            .collect();
        self.types.intern(Type::Object { properties: Vec::new(), calls: vec![Signature::new(params, ret)] })
    }

    /// An instance of the generic `name` of the library's declarations.
    fn library_applied(&mut self, name: &str, args: Vec<TypeId>) -> TypeId {
        match self.library_generic_type(name) {
            Some((_, generic)) => self.types.intern(Type::Instance { generic, args }),
            None => well_known::ERROR,
        }
    }

    /// What a decorator of `decorated` is given first.
    fn decorated_value(&mut self, decorated: &Decorated) -> TypeId {
        let ty = decorated.ty.unwrap_or(well_known::ERROR);
        match decorated.target {
            Target::Class | Target::Method => ty,
            Target::Getter => self.plain_function(&[], ty),
            Target::Setter => self.plain_function(&[("value", ty)], well_known::VOID),
            Target::Accessor => self.library_applied("ClassAccessorDecoratorTarget", vec![decorated.owner, ty]),
            Target::Field => well_known::UNDEFINED,
        }
    }

    /// The type of a decorator written where it is used: its context types the parameters of a function, and
    /// what the type parameters of a call take.
    fn expected_decorator(&mut self, decorated: &Decorated) -> TypeId {
        let ty = decorated.ty.unwrap_or(well_known::ERROR);
        let value = self.decorated_value(decorated);
        let args = if decorated.target == Target::Class { vec![decorated.owner] } else { vec![decorated.owner, ty] };
        let mut context = self.library_applied(decorated.target.context(), args);
        if let Some((name, is_private, is_static)) = &decorated.member {
            let name = self.types.intern(Type::StringLiteral(name.clone()));
            let [private, fixed] = [*is_private, *is_static].map(|is| self.types.intern(Type::BooleanLiteral(is)));
            let parts = [("name", name), ("private", private), ("static", fixed)];
            let properties = parts.map(|(name, ty)| Property::new(name, ty)).to_vec();
            let told = self.types.intern(Type::Object { properties, calls: Vec::new() });
            context = self.intersection(&[context, told]);
        }
        let replacement = match decorated.target {
            Target::Accessor => self.library_applied("ClassAccessorDecoratorResult", vec![decorated.owner, ty]),
            Target::Field => self.plain_function(&[("value", ty)], ty),
            _ => value,
        };
        let ret = self.types.union(&[well_known::VOID, replacement]);
        self.plain_function(&[("target", value), ("context", context)], ret)
    }

    fn check_decorator(&mut self, decorator: &Decorator, decorated: &Decorated) {
        let target = decorated.target;
        let is_typed =
            matches!(crate::flow::unparenthesized(&decorator.expr), Expr::Arrow(_) | Expr::Fn(_) | Expr::Call(_));
        let ty = if is_typed {
            let expected = self.expected_decorator(decorated);
            self.check_expr(&decorator.expr, Some(expected))
        } else {
            self.check_in_context(&decorator.expr)
        };
        let (official, what) = match target {
            Target::Class => (1238, "class"),
            Target::Method | Target::Getter | Target::Setter => (1241, "method"),
            Target::Accessor | Target::Field => (1240, "property"),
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
        let given = self.decorated_value(decorated);
        let first = signature.params.first().map_or(well_known::UNKNOWN, |p| p.ty);
        let is_free = |checker: &Self, ty: TypeId| checker.types.mentions_any(ty, &signature.type_params);
        if !is_free(self, first) && !self.assignable(given, first) {
            self.report_official(official, decorator.expr.span(), unresolved);
            return;
        }
        // What a call would infer for its type parameters may be in the second one, unless it is a primitive.
        let is_generic = !signature.type_params.is_empty();
        let second = signature.params.get(1).map(|param| param.ty);
        if let Some(second) = second.filter(|ty| !is_generic || self.is_primitive(*ty)) {
            let expected = self.expected_decorator(decorated);
            let context = self.first_signature(expected).and_then(|s| s.params.get(1).map(|param| param.ty));
            if context.is_some_and(|context| !self.assignable(context, second)) {
                self.report_official(official, decorator.expr.span(), unresolved);
                return;
            }
        }
        if target == Target::Field && !is_generic {
            self.check_initializer(decorator, decorated.ty, signature.ret);
        }
    }

    /// A field decorator returns nothing or an initializer, which must produce a value of the field's type.
    fn check_initializer(&mut self, decorator: &Decorator, field: Option<TypeId>, returned: TypeId) {
        let Some(field) = field else { return };
        if matches!(self.types.get(returned), Type::Void | Type::Undefined | Type::Error) {
            return;
        }
        let fits = self
            .first_signature(returned)
            .is_some_and(|initializer| initializer.ret == well_known::ERROR || self.assignable(initializer.ret, field));
        if !fits {
            let (shown, wanted) = (self.types.display(returned), self.types.display(field));
            let message = format!(
                "Decorator function return type '{shown}' is not assignable to type 'void | ((value: {wanted}) => {wanted})'."
            );
            self.report_official(1270, decorator.expr.span(), message);
        }
    }
}
