//! An object literal that a pattern takes apart where it is written (007 T005): `const { a } = { a: 1, b: 2 }`. The pattern
//! says which properties the literal may have, as an annotation would, so `b` is TS2353.

use rtc_swc::ast::{BinaryOp, Expr, ObjectLit, ObjectPat, ObjectPatProp, Pat, Prop, PropName, PropOrSpread};
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::codes;

/// The value that parentheses, `as const` or `satisfies` hold.
pub(crate) fn written(expr: &Expr) -> &Expr {
    match crate::flow::unparenthesized(expr) {
        Expr::TsConstAssertion(assertion) => written(&assertion.expr),
        Expr::TsSatisfies(satisfies) => written(&satisfies.expr),
        other => other,
    }
}

/// Whether `pattern` is `{}`. That of a declaration or of a parameter says nothing of its value.
pub(crate) fn is_empty(pattern: &Pat) -> bool {
    matches!(pattern, Pat::Object(object) if object.props.is_empty())
}

impl Checker {
    /// Reports what the default of `part`, a part of another pattern, has that `part` does not name: when it is `{}`, or
    /// when the pattern assigns. A declaration says it where the pattern takes a literal apart.
    pub(crate) fn check_part_default(&mut self, part: &Pat, assigns: bool) {
        if let Pat::Assign(assign) = part
            && (assigns || is_empty(&assign.left))
        {
            self.check_pattern_literal(&assign.left, &assign.right);
        }
    }

    /// Reports the properties of the literals of `init` that `pattern` does not name. A part of the pattern with a default
    /// has the type of that default, and says nothing of the literal.
    pub(crate) fn check_pattern_literal(&mut self, pattern: &Pat, init: &Expr) {
        match (pattern, crate::flow::unparenthesized(init)) {
            (_, Expr::TsConstAssertion(assertion)) => self.check_pattern_literal(pattern, &assertion.expr),
            (_, Expr::Cond(cond)) => {
                self.check_pattern_literal(pattern, &cond.cons);
                self.check_pattern_literal(pattern, &cond.alt);
            }
            (_, Expr::Bin(binary)) if matches!(binary.op, BinaryOp::LogicalOr | BinaryOp::NullishCoalescing) => {
                self.check_pattern_literal(pattern, &binary.left);
                self.check_pattern_literal(pattern, &binary.right);
            }
            (Pat::Assign(assign), _) => self.check_pattern_literal(&assign.left, &assign.right),
            (Pat::Object(pattern), Expr::Object(object)) => self.check_pattern_object(pattern, object),
            (Pat::Array(pattern), Expr::Array(array)) => {
                for (part, value) in pattern.elems.iter().zip(&array.elems) {
                    let (Some(part), Some(value)) = (part, value) else { continue };
                    if value.spread.is_some() || matches!(part, Pat::Rest(_)) {
                        return;
                    }
                    self.check_pattern_literal(part, &value.expr);
                }
            }
            _ => {}
        }
    }

    fn check_pattern_object(&mut self, pattern: &ObjectPat, object: &ObjectLit) {
        // A rest, or a key known only when the program runs, takes any other property.
        let Some(parts) = self.pattern_parts(pattern) else { return };
        for prop in &object.props {
            let PropOrSpread::Prop(prop) = prop else { continue };
            let (key, value) = match prop.as_ref() {
                Prop::KeyValue(pair) => (&pair.key, Some(&*pair.value)),
                Prop::Method(method) => (&method.key, None),
                Prop::Shorthand(name) => {
                    self.check_pattern_name(&parts, &name.sym, name.span);
                    continue;
                }
                Prop::Getter(_) | Prop::Setter(_) | Prop::Assign(_) => continue,
            };
            let Some(name) = self.pattern_key(key) else { continue };
            self.check_pattern_name(&parts, &name, key.span());
            let part = parts.iter().find(|(known, _)| *known == name).and_then(|(_, part)| *part);
            if let (Some(part), Some(value)) = (part, value) {
                self.check_pattern_literal(part, value);
            }
        }
    }

    fn check_pattern_name(&mut self, parts: &[(String, Option<&Pat>)], name: &str, at: Span) {
        if parts.iter().any(|(known, _)| known == name) {
            return;
        }
        let message = format!(
            "Object literal may only specify known properties, and '{name}' is not in the pattern that reads it."
        );
        self.report(codes::EXCESS_PROPERTY, at, message);
    }

    /// The names a pattern reads, each with the pattern that takes its value apart; none when it may read others.
    fn pattern_parts<'p>(&mut self, pattern: &'p ObjectPat) -> Option<Vec<(String, Option<&'p Pat>)>> {
        let mut parts = Vec::new();
        for prop in &pattern.props {
            parts.push(match prop {
                ObjectPatProp::Assign(assign) => (assign.key.id.sym.to_string(), None),
                ObjectPatProp::KeyValue(pair) => (self.pattern_key(&pair.key)?, Some(&*pair.value)),
                ObjectPatProp::Rest(_) => return None,
            });
        }
        Some(parts)
    }

    /// The property that `key` names, when it is known. What is wrong in it is said where the pattern or the literal is
    /// read.
    pub(crate) fn pattern_key(&mut self, key: &PropName) -> Option<String> {
        let reported = self.diagnostics.len();
        let name = self.literal_key_name(key, false);
        self.diagnostics.truncate(reported);
        name
    }
}
