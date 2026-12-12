//! Fields whose type depends on itself (007 FR-001): a field without an annotation takes the type of its
//! initializer, and when that initializer reads, through `this`, a field that reads it back, neither type can be
//! known. The official compiler reports TS7022 at each field of such a cycle.

use std::collections::HashMap;

use rtc_swc::ast::{ClassMember, Expr, Lit, MemberProp, PropName};
use rtc_swc::common::Span;

use crate::binder::Checker;
use crate::classes::prop_name;
use crate::codes;
use crate::walk::{Visit, walk_expr};

impl Checker {
    /// TS7022 at each instance field without an annotation whose initializer reaches itself through `this` reads.
    pub(crate) fn check_field_cycles(&mut self, body: &[ClassMember]) {
        let fields: Vec<(String, Span, &Expr)> = body.iter().filter_map(unannotated_field).collect();
        let reads: HashMap<&str, Vec<String>> = fields
            .iter()
            .map(|(name, _, value)| {
                let mut found = ThisReads(Vec::new());
                found.expr(value);
                (name.as_str(), found.0)
            })
            .collect();
        for (name, span, _) in &fields {
            if reaches(&reads, name, name) {
                let message = format!(
                    "'{name}' implicitly has type 'any' because it does not have a type annotation and is referenced directly or indirectly in its own initializer."
                );
                self.report_numbered(codes::IMPLICIT_ANY, 7022, *span, message);
            }
        }
    }
}

/// An instance field with an initializer and no annotation: its name, where its key is, and its initializer.
fn unannotated_field(member: &ClassMember) -> Option<(String, Span, &Expr)> {
    match member {
        ClassMember::ClassProp(prop) if !prop.is_static && prop.type_ann.is_none() => {
            let name = prop_name(&prop.key).or_else(|| literal_key(&prop.key))?;
            Some((name, rtc_swc::common::Spanned::span(&prop.key), prop.value.as_deref()?))
        }
        ClassMember::PrivateProp(prop) if !prop.is_static && prop.type_ann.is_none() => {
            Some((format!("#{}", prop.key.name), prop.key.span, prop.value.as_deref()?))
        }
        _ => None,
    }
}

/// The name a computed key of a string literal gives (`["a"]`).
fn literal_key(key: &PropName) -> Option<String> {
    let PropName::Computed(computed) = key else { return None };
    match computed.expr.as_ref() {
        Expr::Lit(Lit::Str(s)) => Some(s.value.to_string_lossy().into_owned()),
        _ => None,
    }
}

/// Whether the field `from` reads `target`, directly or through the fields it reads.
fn reaches(reads: &HashMap<&str, Vec<String>>, from: &str, target: &str) -> bool {
    let mut seen: Vec<&str> = Vec::new();
    let mut stack: Vec<&str> = vec![from];
    while let Some(field) = stack.pop() {
        for next in reads.get(field).into_iter().flatten() {
            if next == target {
                return true;
            }
            if !seen.contains(&next.as_str()) && reads.contains_key(next.as_str()) {
                seen.push(next);
                stack.push(next);
            }
        }
    }
    false
}

/// The fields an initializer reads through `this` (`this.a`, `this.#a`, `this["a"]`), outside the functions it
/// makes, which run later.
struct ThisReads(Vec<String>);

impl<'a> Visit<'a> for ThisReads {
    fn expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Arrow(_) | Expr::Fn(_) | Expr::Class(_) => return,
            Expr::Member(member) if matches!(member.obj.as_ref(), Expr::This(_)) => {
                let name = match &member.prop {
                    MemberProp::Ident(name) => Some(name.sym.to_string()),
                    MemberProp::PrivateName(name) => Some(format!("#{}", name.name)),
                    MemberProp::Computed(computed) => match computed.expr.as_ref() {
                        Expr::Lit(Lit::Str(s)) => Some(s.value.to_string_lossy().into_owned()),
                        _ => None,
                    },
                };
                self.0.extend(name);
            }
            _ => {}
        }
        walk_expr(self, expr);
    }
}
