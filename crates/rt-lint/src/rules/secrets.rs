//! `lint::secret-literal`: a text that looks random with the name of a secret.

use rtc_diag::{Code, Diagnostic};
use rtc_swc::ast::{AssignTarget, Expr, Lit, Prop, PropOrSpread, SimpleAssignTarget};
use rtc_swc::common::Spanned;

use crate::module::{Module, bare, key};
use crate::names::{member_name, str_text};
use crate::words;

/// The words that name a secret.
const SECRET: [&str; 6] = ["key", "secret", "token", "password", "passwd", "passphrase"];
/// The words that say that a value is for everybody.
const PUBLIC: [&str; 2] = ["public", "publishable"];
/// The shortest text that is looked at.
const SHORTEST: usize = 16;
/// The bits per character from which a text looks random; a word of a language stays under 3.
const RANDOM_BITS: f64 = 3.5;

/// The texts that look like a secret.
pub fn check(module: &Module<'_>, out: &mut Vec<Diagnostic>) {
    for slot in &module.nodes.slots {
        out.extend(slot.init.and_then(|value| secret(module, slot.name, value)));
    }
    for expr in &module.nodes.exprs {
        match expr {
            Expr::Object(object) => {
                for prop in &object.props {
                    if let PropOrSpread::Prop(prop) = prop
                        && let Prop::KeyValue(pair) = prop.as_ref()
                    {
                        out.extend(key(&pair.key).and_then(|name| secret(module, name, &pair.value)));
                    }
                }
            }
            Expr::Assign(assign) => {
                let name = match &assign.left {
                    AssignTarget::Simple(SimpleAssignTarget::Ident(ident)) => Some(&*ident.id.sym),
                    AssignTarget::Simple(SimpleAssignTarget::Member(member)) => member_name(&member.prop),
                    _ => None,
                };
                out.extend(name.and_then(|name| secret(module, name, &assign.right)));
            }
            _ => {}
        }
    }
}

fn secret(module: &Module<'_>, name: &str, value: &Expr) -> Option<Diagnostic> {
    let text = match bare(value) {
        Expr::Lit(Lit::Str(str)) => str_text(str),
        Expr::Tpl(template) if template.exprs.is_empty() => template.quasis.first()?.cooked.as_ref()?.as_str()?,
        _ => return None,
    };
    let words = words::of_name(name);
    let has = |list: &[&str]| words.iter().any(|word| list.contains(&word.as_str()));
    let found = has(&SECRET) && !has(&PUBLIC) && looks_random(text);
    let message = format!("the text of `{name}` looks like a secret");
    found.then(|| module.finding(Code::LintSecretLiteral, message, value.span(), "written in the code"))
}

/// Whether a text has the letters and the digits of something a machine made.
fn looks_random(text: &str) -> bool {
    let known = |c: char| c.is_ascii_alphanumeric() || "+/=_-.:".contains(c);
    text.len() >= SHORTEST
        && text.chars().all(known)
        && !text.contains("://")
        && text.contains(|c: char| c.is_ascii_digit())
        && text.contains(|c: char| c.is_ascii_alphabetic())
        && bits(text) >= RANDOM_BITS
}

/// The entropy of the characters of a text (Shannon), in bits for each one.
fn bits(text: &str) -> f64 {
    let mut counts = [0_u32; 128];
    text.bytes().filter(u8::is_ascii).for_each(|byte| counts[usize::from(byte)] += 1);
    let length = f64::from(counts.iter().sum::<u32>());
    let share = |count: &u32| f64::from(*count) / length;
    counts.iter().filter(|count| **count > 0).map(share).map(|share| -share * share.log2()).sum()
}
