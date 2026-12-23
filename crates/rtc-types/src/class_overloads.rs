//! The methods of a class that are declared without a body: the overloads of the one that follows them, or an error.

use rtc_swc::ast::{ClassMember, ClassMethod, Function, MethodKind, PrivateMethod, PropName};
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::class_check::accessor_name;
use crate::codes;

/// A method as a class writes it, private or not.
pub(crate) struct WrittenMethod<'m> {
    /// Its name with a fixed key.
    pub name: Option<String>,
    pub function: &'m Function,
    pub kind: MethodKind,
    pub is_static: bool,
    /// Whether nothing has to implement it: it is abstract or optional.
    is_open: bool,
    /// Where its name is.
    pub at: Span,
    key: Option<&'m PropName>,
}

impl<'m> WrittenMethod<'m> {
    /// The method that `member` is.
    pub fn of(member: &'m ClassMember) -> Option<Self> {
        match member {
            ClassMember::Method(method) => Some(Self::of_method(method)),
            ClassMember::PrivateMethod(method) => Some(Self::of_private(method)),
            _ => None,
        }
    }

    pub fn of_method(method: &'m ClassMethod) -> Self {
        Self {
            name: accessor_name(&method.key),
            function: &method.function,
            kind: method.kind,
            is_static: method.is_static,
            is_open: method.is_abstract || method.is_optional,
            at: method.key.span(),
            key: Some(&method.key),
        }
    }

    pub fn of_private(method: &'m PrivateMethod) -> Self {
        Self {
            name: Some(format!("#{}", method.key.name)),
            function: &method.function,
            kind: method.kind,
            is_static: method.is_static,
            is_open: false,
            at: method.key.span,
            key: None,
        }
    }

    /// Whether it is a method without a body.
    pub fn is_overload(&self) -> bool {
        self.kind == MethodKind::Method && self.function.body.is_none()
    }

    /// Whether `other` is a method of the same name and side of the class.
    fn is_same(&self, other: &Self) -> bool {
        let is_method = self.kind == MethodKind::Method && other.kind == MethodKind::Method;
        is_method && self.name.is_some() && self.name == other.name && self.is_static == other.is_static
    }

    /// Whether `members`, those of its class, have a declaration of it without a body.
    pub fn has_overloads(&self, members: &[ClassMember]) -> bool {
        members.iter().filter_map(WrittenMethod::of).any(|other| other.is_overload() && self.is_same(&other))
    }
}

impl Checker {
    /// A method without a body: it has no return to infer its type from (TS7010, as `noImplicitAny` asks), and its
    /// implementation, or another overload, is the member right after it unless it is abstract or optional.
    pub(crate) fn check_bodiless_method(&mut self, member: &ClassMember, later: &[ClassMember]) {
        let Some(method) = WrittenMethod::of(member).filter(WrittenMethod::is_overload) else { return };
        if method.function.return_type.is_none()
            && let Some(shown) = method.key.map_or_else(|| method.name.clone(), |key| self.key_text(key))
        {
            let message =
                format!("'{shown}', which lacks return-type annotation, implicitly has an 'any' return type.");
            self.report_numbered(codes::IMPLICIT_ANY, 7010, method.at, message);
        }
        if method.is_open || self.ambient {
            return;
        }
        let implemented = later
            .iter()
            .filter_map(WrittenMethod::of)
            .any(|other| other.function.body.is_some() && method.is_same(&other));
        let next = later.first().and_then(WrittenMethod::of);
        if !implemented || !next.as_ref().is_some_and(|next| method.is_same(next)) {
            self.implementation_expected(&method, next);
        }
    }

    /// An overload whose implementation does not follow it, reported as the official compiler does by the member
    /// that does follow: one of the same name but another `static` mark (TS2387, TS2388), an implementation of
    /// another name (TS2389), or anything else (TS2391).
    fn implementation_expected(&mut self, method: &WrittenMethod<'_>, next: Option<WrittenMethod<'_>>) {
        if let Some(next) = next.filter(|next| next.kind == MethodKind::Method) {
            if method.name.is_some() && next.name == method.name {
                if method.is_static != next.is_static {
                    let (official, message) = if method.is_static {
                        (2387, "Function overload must be static.")
                    } else {
                        (2388, "Function overload must not be static.")
                    };
                    self.report_official(official, next.at, message.to_owned());
                }
                return;
            }
            if next.function.body.is_some() {
                let name = method.name.as_deref().unwrap_or_default();
                let message = format!("Function implementation name must be '{name}'.");
                self.report_official(2389, next.at, message);
                return;
            }
        }
        let message = "Function implementation is missing or not immediately following the declaration.";
        self.report_official(2391, method.at, message.to_owned());
    }
}
