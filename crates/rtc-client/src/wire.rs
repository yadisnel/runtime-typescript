//! The code of the browser for the inputs and the outputs of the server functions: `contracts/wire.md` says what each type
//! is in JSON, and `rtc-types` which form each function has.

use rtc_swc::ast::{BinaryOp, Expr, UnaryOp};
use rtc_types::{WireForm, WireMember, WirePart};

use crate::tree;

/// The value that a function changes.
const VALUE: &str = "@value";
/// The numbers that are a text in JSON.
const SPECIALS: [&str; 4] = ["NaN", "Infinity", "-Infinity", "-0"];

/// Which way a value goes in the browser.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Way {
    /// From JSON.
    Read,
    /// To JSON.
    Write,
}

/// The name of a type that the browser does not have.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Missing(pub &'static str);

/// The function that changes a whole value of `form`; none when it stays as it is. `forms` has those that others name.
///
/// # Errors
///
/// The browser does not have a type of the value.
pub(crate) fn function(forms: &[WireForm], form: &WireForm, way: Way) -> Result<Option<Expr>, Missing> {
    let mut coder = Coder { forms, way, known: Vec::new(), named: Vec::new() };
    let Some(whole) = coder.change(form)? else { return Ok(None) };
    if coder.named.is_empty() {
        return Ok(Some(whole));
    }
    let mut stmts: Vec<_> = coder.named.into_iter().map(|(name, code)| tree::constant(&name, code)).collect();
    stmts.push(tree::give(whole));
    Ok(Some(tree::call(tree::doing(&[], stmts), Vec::new())))
}

struct Coder<'f> {
    forms: &'f [WireForm],
    way: Way,
    /// The places of the forms that have a function, or that are getting it.
    known: Vec<usize>,
    named: Vec<(String, Expr)>,
}

type Coded = Result<Expr, Missing>;

fn value() -> Expr {
    tree::name(VALUE)
}

fn same(left: Expr, right: Expr) -> Expr {
    tree::binary(BinaryOp::EqEqEq, left, right)
}

/// `test ? instead : made`
fn unless(test: Expr, instead: &str, made: Expr) -> Expr {
    tree::choice(test, tree::name(instead), made)
}

impl Coder<'_> {
    /// The function that changes a value of `form`; none when it stays as it is.
    fn change(&mut self, form: &WireForm) -> Result<Option<Expr>, Missing> {
        let place = match form {
            WireForm::Same => return Ok(None),
            WireForm::Scalar(name) => {
                return Ok(self.scalar(name)?.map(|function| tree::name(&format!("@{function}"))));
            }
            WireForm::At(place) => *place,
            compound => return self.compound(compound).map(Some),
        };
        let name = format!("@of{place}");
        if !self.known.contains(&place) {
            self.known.push(place);
            let forms = self.forms;
            let code = self.compound(&forms[place])?;
            self.named.push((name.clone(), code));
        }
        Ok(Some(tree::name(&name)))
    }

    /// The function of `std/ui/client/values.ts` for a type without parts.
    fn scalar(&self, name: &'static str) -> Result<Option<&'static str>, Missing> {
        Ok(Some(match (name, self.way) {
            ("number" | "f32", Way::Read) => "numeric",
            ("number" | "f32", Way::Write) => "numeral",
            ("i64" | "u64" | "bigint", Way::Read) => "integer",
            ("i64" | "u64" | "bigint", Way::Write) => "digits",
            ("Date", Way::Read) => "date",
            ("Date", Way::Write) => "instant",
            ("URL", Way::Read) => "address",
            ("decimal", Way::Read) => "exact",
            // `JSON.stringify` writes their text.
            ("URL" | "decimal", Way::Write) => return Ok(None),
            ("Uint8Array", Way::Read) => "bytes",
            ("Uint8Array", Way::Write) => "base64",
            _ => return Err(Missing(name)),
        }))
    }

    fn applied(&mut self, form: &WireForm, value: Expr) -> Coded {
        Ok(match self.change(form)? {
            Some(function) => tree::call(function, vec![value]),
            None => value,
        })
    }

    /// An element of a list, where JSON has `null` for `undefined`.
    fn element(&mut self, part: &WirePart, value: Expr) -> Coded {
        let made = self.applied(&part.form, value.clone())?;
        Ok(match self.way {
            Way::Read if part.may_miss && !part.has_null => unless(same(value, tree::null()), "undefined", made),
            // `JSON.stringify` writes the `null`.
            Way::Write if part.may_miss => unless(same(value, tree::name("undefined")), "undefined", made),
            _ => made,
        })
    }

    /// The elements of a list with an element of each type.
    fn elements(&mut self, parts: &[WirePart]) -> Coded {
        let mut all = Vec::new();
        for (at, part) in parts.iter().enumerate() {
            let place = tree::number(u32::try_from(at).map_or(0.0, f64::from));
            all.push(tree::one(self.element(part, tree::at(value(), place))?));
        }
        Ok(tree::list(all))
    }

    /// The function that gives the other form of a value with parts.
    fn compound(&mut self, form: &WireForm) -> Coded {
        let mapped = |list: Expr, each: Expr| tree::call(tree::member(list, "map"), vec![tree::giving(&[VALUE], each)]);
        let made = match form {
            WireForm::List(part) => mapped(value(), self.element(part, value())?),
            WireForm::Tuple(parts) => self.elements(parts)?,
            WireForm::Collection(parts) => {
                let each = if let [only] = &parts[..] { self.element(only, value())? } else { self.elements(parts)? };
                match self.way {
                    Way::Read => tree::made(if parts.len() > 1 { "Map" } else { "Set" }, vec![mapped(value(), each)]),
                    Way::Write => mapped(tree::list(vec![tree::every(value())]), each),
                }
            }
            WireForm::Object(properties) => {
                let mut all = vec![tree::spread(value())];
                for (name, part) in properties {
                    let own = tree::member(value(), name);
                    let made = self.applied(&part.form, own.clone())?;
                    let is_gone = same(own, tree::name("undefined"));
                    let made = if part.may_miss { unless(is_gone, "undefined", made) } else { made };
                    all.push(tree::property(name, made));
                }
                tree::object(all)
            }
            WireForm::Union { is_alone, members } => self.union(*is_alone, members)?,
            WireForm::Same | WireForm::Scalar(_) | WireForm::At(_) => self.applied(form, value())?,
        };
        Ok(tree::giving(&[VALUE], made))
    }

    fn union(&mut self, is_alone: bool, members: &[WireMember]) -> Coded {
        let has_lists = members.iter().any(is_list);
        let mut cases = Vec::new();
        for member in members {
            let change = self.change(&member.form)?;
            if is_alone && change.is_none() {
                continue;
            }
            let made = |value: Expr| match change {
                Some(function) => tree::call(function, vec![value]),
                None => value,
            };
            let place = u32::try_from(member.place).map_or(0.0, f64::from);
            cases.push(match self.way {
                Way::Read if is_alone => (is_wire(member, has_lists), made(value())),
                Way::Write if is_alone => (is_own(member, has_lists), made(value())),
                Way::Read => (
                    same(tree::at(value(), tree::number(0.0)), tree::number(place)),
                    made(tree::at(value(), tree::number(1.0))),
                ),
                Way::Write => {
                    let pair = vec![tree::one(tree::number(place)), tree::one(made(value()))];
                    (is_own(member, has_lists), tree::list(pair))
                }
            });
        }
        // What is none of the others is the last one, unless there are members that stay as they are.
        let last = if cases.len() == members.len() { cases.pop() } else { None };
        let rest = last.map_or_else(value, |(_, made)| made);
        Ok(cases.into_iter().rev().fold(rest, |rest, (test, made)| tree::choice(test, made, rest)))
    }
}

/// Whether the values of `member` are lists in JSON.
fn is_list(member: &WireMember) -> bool {
    matches!(member.kind.as_str(), "list" | "Map" | "Set" | "HashMap" | "HashSet")
}

fn is_type(name: &str) -> Expr {
    same(tree::unary(UnaryOp::TypeOf, value()), tree::text(name))
}

fn is_array() -> Expr {
    tree::global("Array", "isArray", vec![value()])
}

fn any(tests: impl Iterator<Item = Expr>) -> Expr {
    tests.reduce(|a, b| tree::binary(BinaryOp::LogicalOr, a, b)).unwrap_or_else(|| tree::truth(false))
}

fn both(one: Expr, other: Expr) -> Expr {
    tree::binary(BinaryOp::LogicalAnd, one, other)
}

/// Whether the value of the program is one of `member`.
fn is_own(member: &WireMember, has_lists: bool) -> Expr {
    match (member.kind.as_str(), &member.form) {
        // An integer of 64 bits is a `bigint` in the browser.
        ("number", WireForm::Scalar("i64" | "u64")) => is_type("bigint"),
        (kind @ ("number" | "string" | "boolean" | "bigint"), _) => is_type(kind),
        ("null", _) => same(value(), tree::null()),
        ("list", _) => is_array(),
        ("object", _) => is_object(member, has_lists),
        ("decimal", _) => tree::runtime("isExact", vec![value()]),
        (name, _) if name.starts_with(|c: char| c.is_ascii_uppercase()) => {
            tree::binary(BinaryOp::InstanceOf, value(), tree::name(name.trim_start_matches("Hash")))
        }
        (literal, _) => same(value(), of_literal(literal)),
    }
}

/// Whether the value of JSON is one of `member`.
fn is_wire(member: &WireMember, has_lists: bool) -> Expr {
    match &member.form {
        WireForm::Scalar("number" | "f32") => {
            let specials = SPECIALS.into_iter().map(|text| tree::one(tree::text(text))).collect();
            let is_special = tree::call(tree::member(tree::list(specials), "includes"), vec![value()]);
            any([is_type("number"), is_special].into_iter())
        }
        WireForm::Scalar("Date") => any([is_type("number"), same(value(), tree::null())].into_iter()),
        WireForm::Scalar(_) => is_type("string"),
        _ if is_list(member) => is_array(),
        _ => is_own(member, has_lists),
    }
}

fn is_object(member: &WireMember, has_lists: bool) -> Expr {
    let is_one = both(is_type("object"), tree::binary(BinaryOp::NotEqEq, value(), tree::null()));
    let is_one = if has_lists { both(is_one, tree::unary(UnaryOp::Bang, is_array())) } else { is_one };
    let Some((name, values)) = &member.mark else { return is_one };
    let own = values.iter().map(|text| same(tree::member(value(), name), of_literal(text)));
    both(is_one, any(own))
}

/// The value of a literal type by its text: a word, a number, or a text between quotes with the escapes of Rust.
fn of_literal(text: &str) -> Expr {
    if let Ok(value) = text.parse::<bool>() {
        return tree::truth(value);
    }
    if let Ok(value) = text.parse::<f64>() {
        return tree::number(value);
    }
    let mut out = String::new();
    let inside = text.strip_prefix('"').and_then(|text| text.strip_suffix('"'));
    let mut rest = inside.unwrap_or(text).chars();
    while let Some(c) = rest.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match rest.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('0') => out.push('\0'),
            Some('u') => {
                let digits: String = rest.by_ref().take_while(|c| *c != '}').filter(|c| *c != '{').collect();
                out.extend(u32::from_str_radix(&digits, 16).ok().and_then(char::from_u32));
            }
            Some(other) => out.push(other),
            None => {}
        }
    }
    tree::text(&out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_literal_has_the_value_of_its_text() {
        assert_eq!(of_literal("true"), tree::truth(true));
        assert_eq!(of_literal("-2.5"), tree::number(-2.5));
        for text in ["", "ok", "a \"b\"", "\n\t\r\0", "\u{200b}é", "\\n", "'"] {
            assert_eq!(of_literal(&format!("{text:?}")), tree::text(text));
        }
    }

    #[test]
    fn a_type_that_the_browser_does_not_have_is_told() {
        let part = WirePart { form: WireForm::Scalar("Blob"), ..WirePart::default() };
        let list = [WireForm::List(Box::new(part))];
        assert_eq!(function(&list, &WireForm::At(0), Way::Read), Err(Missing("Blob")));
        assert_eq!(function(&[], &WireForm::Same, Way::Write), Ok(None));
    }
}
