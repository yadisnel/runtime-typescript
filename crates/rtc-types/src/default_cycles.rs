//! The names of a pattern or of a list of parameters whose defaults lead back to themselves: in `(a = b, b = a)` neither
//! has a type of its own (TS7022).

use rtc_swc::ast::{Expr, ObjectPatProp, Pat, PropName};
use rtc_swc::common::Span;

use crate::binder::Checker;
use crate::check_decl::annotated;
use crate::codes;
use crate::walk::{Visit, walk_expr};

/// A name that takes its type from expressions, with the names those read.
struct Taken {
    name: String,
    at: Span,
    reads: Vec<String>,
    /// Whether it only reads them in the computed key it is taken from.
    is_by_key: bool,
}

/// The names an expression reads to have a type: not those inside its functions, which run later, nor the value of an
/// assertion, whose type is written.
#[derive(Default)]
struct Reads(Vec<String>);

impl<'a> Visit<'a> for Reads {
    fn expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Ident(ident) => self.0.push(ident.sym.to_string()),
            Expr::Arrow(_) | Expr::Fn(_) | Expr::Class(_) | Expr::TsAs(_) | Expr::TsTypeAssertion(_) => {}
            other => walk_expr(self, other),
        }
    }
}

/// The names `expr` reads for its type.
pub(crate) fn read_for_type(expr: &Expr) -> Vec<String> {
    let mut reads = Reads::default();
    reads.expr(expr);
    reads.0
}

/// The names the defaults and the computed keys of `pat` read for their types.
pub(crate) fn read_by_defaults(pat: &Pat) -> Vec<String> {
    let mut reads = Reads::default();
    reads.pat(pat);
    reads.0
}

/// Adds the names `pat` binds with a default or by a computed key; `keys` is what the key around it reads.
fn collect(pat: &Pat, default: Option<&Expr>, keys: &[String], out: &mut Vec<Taken>) {
    match pat {
        Pat::Ident(binding) => {
            // A default gives the name a type whatever its key is.
            let reads = default.map_or_else(|| keys.to_vec(), read_for_type);
            if !reads.is_empty() {
                let is_by_key = default.is_none();
                out.push(Taken { name: binding.id.sym.to_string(), at: binding.id.span, reads, is_by_key });
            }
        }
        Pat::Assign(assign) => collect(&assign.left, Some(&assign.right), keys, out),
        Pat::Array(array) => array.elems.iter().flatten().for_each(|element| collect(element, None, &[], out)),
        Pat::Rest(rest) => collect(&rest.arg, None, &[], out),
        Pat::Object(object) => {
            for prop in &object.props {
                match prop {
                    ObjectPatProp::KeyValue(pair) => {
                        let keys = match &pair.key {
                            PropName::Computed(computed) => read_for_type(&computed.expr),
                            _ => Vec::new(),
                        };
                        collect(&pair.value, None, &keys, out);
                    }
                    ObjectPatProp::Assign(own) => {
                        collect(&Pat::Ident(own.key.clone()), own.value.as_deref(), &[], out);
                    }
                    ObjectPatProp::Rest(rest) => collect(&rest.arg, None, &[], out),
                }
            }
        }
        Pat::Invalid(_) | Pat::Expr(_) => {}
    }
}

/// Whether the type of `names[start]` leads back to it.
fn is_circular(names: &[Taken], start: usize) -> bool {
    let mut seen = vec![false; names.len()];
    let mut pending = vec![start];
    while let Some(current) = pending.pop() {
        for (next, taken) in names.iter().enumerate() {
            if !names[current].reads.contains(&taken.name) {
                continue;
            }
            if next == start {
                return true;
            }
            if !std::mem::replace(&mut seen[next], true) {
                pending.push(next);
            }
        }
    }
    false
}

impl Checker {
    /// TS7022 at each name of `pats`, parameters or the pattern of a variable, whose default needs its own type; TS7031
    /// at one whose computed key does, when `has_value` says that its pattern has a value.
    pub(crate) fn check_default_cycles(&mut self, pats: &[&Pat], has_value: bool) {
        let mut names = Vec::new();
        for pat in pats.iter().filter(|pat| !annotated(pat)) {
            collect(pat, None, &[], &mut names);
        }
        for start in 0..names.len() {
            if !is_circular(&names, start) {
                continue;
            }
            if names[start].is_by_key && has_value {
                self.report_untyped_element(&names[start].name, names[start].at);
            } else {
                self.report_own_type(&names[start].name, names[start].at);
            }
        }
    }

    /// TS7022 at `at`, where `name` is declared.
    pub(crate) fn report_own_type(&mut self, name: &str, at: Span) {
        let message = format!(
            "'{name}' implicitly has type 'any' because it does not have a type annotation and is referenced directly or indirectly in its own initializer."
        );
        self.report_numbered(codes::IMPLICIT_ANY, 7022, at, message);
    }
}
