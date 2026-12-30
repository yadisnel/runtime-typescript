//! The types of the functions that the decorators of a generic class see. The class evaluates them once, for all its type
//! arguments, so each type parameter stands there for its constraint, or for `unknown`.

use rtc_swc::ast::{Class, Expr, Function, TsType, TsTypeParamDecl};
use rtc_swc::common::Spanned;
use rtc_syntax::walk::{self, Visit};

use super::class::Rewriter;

/// What a type of a class becomes where the class has no type arguments.
#[derive(Clone, Debug, Default)]
pub(super) struct Erased {
    /// Each name, with the type that takes its place.
    names: Vec<(String, String)>,
    /// The type of the objects of the class.
    pub instance: String,
    pub is_generic: bool,
}

impl Erased {
    /// `ty`, the text of a type, with the types of the class changed.
    pub fn text(&self, ty: &str) -> String {
        replaced(ty, &self.names)
    }

    /// What gives back the type `ty` to a value that a decorator has seen with another.
    pub fn back(&self, ty: &str) -> String {
        if self.text(ty) == ty { String::new() } else { format!(" as {ty}") }
    }
}

impl Rewriter<'_, '_> {
    /// The types of `class`, called `called`.
    pub(super) fn erased_types(&self, class: &Class, called: &str) -> Erased {
        let mut names = self.erased_names(class.type_params.as_deref(), &[]);
        let given: Vec<&str> = names.iter().map(|(_, ty)| ty.as_str()).collect();
        if given.is_empty() {
            return Erased { names, instance: called.to_owned(), is_generic: false };
        }
        let instance = format!("{called}<{}>", given.join(", "));
        names.push(("this".to_owned(), instance.clone()));
        Erased { names, instance, is_generic: true }
    }

    /// The types of the class for its member `function`, which may have type parameters of its own.
    pub(super) fn erased_within(&self, function: &Function) -> Erased {
        let mut names = self.erased_names(function.type_params.as_deref(), &self.types.names);
        // The first one with a name hides the others.
        names.extend(self.types.names.iter().cloned());
        Erased { names, ..self.types.clone() }
    }

    /// The type parameters `params`, whose constraints may name those of `around`, the ones before them and themselves.
    fn erased_names(&self, params: Option<&TsTypeParamDecl>, around: &[(String, String)]) -> Vec<(String, String)> {
        let mut names: Vec<(String, String)> = Vec::new();
        for param in params.iter().flat_map(|list| &list.params) {
            let own = (param.name.sym.to_string(), "unknown".to_owned());
            let known: Vec<_> = names.iter().cloned().chain([own.clone()]).chain(around.iter().cloned()).collect();
            let limit = param.constraint.as_ref().map(|limit| replaced(self.text_of(limit.span()), &known));
            names.push((own.0, limit.map_or(own.1, |limit| format!("({limit})"))));
        }
        names
    }
}

/// `ty`, the text of a type, with the names in it that `names` has changed. The names of its members and parameters,
/// and what is in its literals, are not types.
fn replaced(ty: &str, names: &[(String, String)]) -> String {
    let is_part = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    let (mut out, mut rest) = (String::new(), ty);
    while let Some(first) = rest.chars().next() {
        let end = if matches!(first, '"' | '\'') {
            rest[1..].find(first).map_or(rest.len(), |end| end + 2)
        } else if is_part(first) {
            rest.find(|c| !is_part(c)).unwrap_or(rest.len())
        } else {
            first.len_utf8()
        };
        let (word, after) = rest.split_at(end);
        let next = after.trim_start().trim_start_matches('?').trim_start();
        let is_name = next.starts_with(':') || next.starts_with("is ") || out.trim_end().ends_with('.');
        let given = names.iter().find(|(name, _)| name == word && !is_name);
        out.push_str(given.map_or(word, |(_, ty)| ty));
        rest = after;
    }
    out
}

/// Whether the code of `function` uses the object it is called on, or says its type.
pub(super) fn uses_object(function: &Function, text: &str) -> bool {
    struct Uses(bool);
    impl<'a> Visit<'a> for Uses {
        fn expr(&mut self, expr: &'a Expr) {
            self.0 |= matches!(expr, Expr::This(_) | Expr::SuperProp(_));
            walk::walk_expr(self, expr);
        }
        fn ts_type(&mut self, ty: &'a TsType) {
            self.0 |= matches!(ty, TsType::TsThisType(_));
            walk::walk_type(self, ty);
        }
    }
    let mut uses = Uses(false);
    walk::walk_function(&mut uses, function);
    // `super.x = 1` has no expression for its target.
    uses.0 || text.contains("super")
}

#[cfg(test)]
mod tests {
    use super::replaced;

    #[test]
    fn only_the_types_change() {
        let names = [("T".to_owned(), "unknown".to_owned()), ("this".to_owned(), "Box<unknown>".to_owned())];
        let of = |ty: &str| replaced(ty, &names);
        assert_eq!(of("T[]"), "unknown[]");
        assert_eq!(of("Map<T, TT | \"T\">"), "Map<unknown, TT | \"T\">");
        assert_eq!(of("(T: T, x?: T) => this"), "(T: unknown, x?: unknown) => Box<unknown>");
        assert_eq!(of("this is T"), "this is unknown");
        assert_eq!(of("ns.T"), "ns.T");
    }
}
