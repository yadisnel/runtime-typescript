//! The conversions and accessors of the syntax tree that rt calls from other crates, or that the parser and the
//! generator call only on paths the fixtures reach rarely: each gives the variant or the text it is for.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use crate::ast::list::ListFormat;
use crate::ast::{
    BigInt, BigIntValue, BindingIdent, Bool, ComputedPropName, EsReserved, Expr, Id, Ident,
    IdentName, JSXText, Lit, MemberProp, Null, Number, PropName, Regex, Str, TsEnumMemberId, TsLit,
    TsModuleName,
};
use crate::atoms::wtf8::Wtf8Buf;
use crate::atoms::{Atom, Wtf8Atom};
use crate::common::{DUMMY_SP, SyntaxContext};

fn atom(s: &str) -> Atom {
    Atom::new(s)
}

fn string(s: &str) -> Str {
    Str::from(atom(s))
}

fn number(value: f64) -> Number {
    Number::from(value)
}

fn bigint() -> BigInt {
    BigInt::from(BigIntValue::parse_bytes(b"12", 10).expect("a big integer"))
}

fn hash_of<T: Hash>(value: &T) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

#[test]
fn atoms_compare_hash_and_read_as_text() {
    let (a, b) = (atom("a"), atom("b"));
    assert!(a < b && a.cmp(&b).is_lt() && a.partial_cmp(&b).is_some());
    assert_eq!(hash_of(&a), hash_of(&atom("a")));
    let owned = String::from("a");
    assert!(*"a" == a && a == "a" && a == owned);
    let w = Wtf8Atom::from(a.clone());
    assert_eq!(
        (w.as_str(), w.as_atom(), w.to_string_lossy().as_ref()),
        (Some("a"), Some(&a), "a")
    );
    assert_eq!(Wtf8Atom::from("b"), b);
    let mut buf = Wtf8Buf::default();
    buf.push_str("c");
    assert_eq!(Wtf8Atom::from(&buf).as_str(), Some("c"));
    assert_eq!(buf.as_str(), Some("c"));
    assert_eq!(crate::atoms::wtf8::to_string_lossy(b"c"), "c");
    assert_eq!(
        crate::atoms::wtf8::to_string_lossy(b"\xED\xA0\x80c"),
        "\u{FFFD}c",
        "a lone surrogate"
    );
    assert!(format!("{buf:?}").contains('c'));
}

#[test]
fn literals_convert_to_their_variants() {
    assert!(matches!(Lit::from(string("s")), Lit::Str(_)));
    assert_eq!(
        Lit::from(string("s")).as_str().map(|s| s.value.as_str()),
        Some(Some("s"))
    );
    assert!(matches!(
        Lit::from(Bool::from(true)),
        Lit::Bool(Bool { value: true, .. })
    ));
    assert!(Lit::from(Bool::from(false)).as_str().is_none());
    assert!(matches!(Lit::from(Null { span: DUMMY_SP }), Lit::Null(_)));
    assert!(matches!(Lit::from(number(1.0)), Lit::Num(_)));
    assert!(matches!(Lit::from(bigint()), Lit::BigInt(_)));
    assert!(matches!(
        Lit::from(Regex {
            span: DUMMY_SP,
            exp: atom("x"),
            flags: atom("g")
        }),
        Lit::Regex(_)
    ));
    let text = JSXText {
        span: DUMMY_SP,
        value: Wtf8Atom::from("t"),
        raw: atom("t"),
    };
    assert!(matches!(Lit::from(text), Lit::JSXText(_)));
    assert_eq!(Str::from(Wtf8Atom::from("w")).value.as_str(), Some("w"));
    assert_eq!(Number::from(3_usize).value, 3.0);
}

#[test]
fn numbers_are_equal_and_hash_as_javascript_values() {
    assert_eq!(number(f64::NAN), number(f64::NAN), "NaN is one value");
    assert_ne!(number(0.0), number(-0.0), "the sign of zero counts");
    assert_eq!(number(2.0), number(2.0));
    assert_eq!(hash_of(&number(f64::NAN)), hash_of(&number(f64::NAN)));
    assert_ne!(hash_of(&number(0.0)), hash_of(&number(-0.0)));
}

#[test]
fn typescript_names_and_literals_convert() {
    assert_eq!(
        TsLit::from(string("s")).as_str().map(|s| s.value.as_str()),
        Some(Some("s"))
    );
    for lit in [
        TsLit::from(number(1.0)),
        TsLit::from(Bool::from(true)),
        TsLit::from(bigint()),
    ] {
        assert!(lit.as_str().is_none());
        assert_eq!(crate::common::Spanned::span(&lit), DUMMY_SP);
    }
    let ident = Ident::from(atom("m"));
    assert!(TsEnumMemberId::from(string("e")).as_str().is_some());
    assert!(TsEnumMemberId::Ident(ident.clone()).as_str().is_none());
    assert_eq!(
        crate::common::Spanned::span(&TsEnumMemberId::from(string("e"))),
        DUMMY_SP
    );
    assert!(TsModuleName::from(string("mod")).as_str().is_some());
    assert!(TsModuleName::from(ident).as_str().is_none());
    assert_eq!(
        crate::common::Spanned::span(&TsModuleName::from(string("mod"))),
        DUMMY_SP
    );
}

#[test]
fn property_names_convert_and_read_as_text() {
    let ident = IdentName::from(atom("p"));
    assert!(matches!(PropName::from(ident.clone()), PropName::Ident(_)));
    assert!(PropName::from(string("s")).as_str().is_some());
    assert!(PropName::from(number(1.0)).as_str().is_none());
    assert!(matches!(PropName::from(bigint()), PropName::BigInt(_)));
    let computed = ComputedPropName {
        span: DUMMY_SP,
        expr: Box::new(Expr::Lit(Lit::from(number(1.0)))),
    };
    assert!(matches!(PropName::from(computed), PropName::Computed(_)));
    assert!(matches!(
        MemberProp::from(PropName::from(ident)),
        MemberProp::Ident(_)
    ));
    let computed = ComputedPropName {
        span: DUMMY_SP,
        expr: Box::new(Expr::Lit(Lit::from(number(1.0)))),
    };
    assert!(matches!(
        MemberProp::from(PropName::from(computed)),
        MemberProp::Computed(_)
    ));
    assert!(matches!(
        MemberProp::from(PropName::from(string("s"))),
        MemberProp::Computed(_)
    ));
}

#[test]
fn identifiers_convert_and_know_their_reserved_words() {
    let ident = Ident::from((atom("x"), DUMMY_SP));
    let id: Id = ident.clone().into();
    assert_eq!(Ident::from(id).sym, ident.sym);
    let binding = BindingIdent {
        id: ident.clone(),
        type_ann: None,
    };
    assert_eq!(Ident::from(&binding).sym, ident.sym);
    assert!(!binding.is_reserved());
    assert_eq!(IdentName::from((atom("n"), DUMMY_SP)).sym, atom("n"));
    assert!("enum".is_reserved() && !"x".is_reserved());
    assert!("eval".is_reserved_in_strict_bind() && !"x".is_reserved_in_strict_bind());
    let _ = SyntaxContext::empty();
}

#[test]
fn list_formats_name_their_brackets() {
    for (format, open, close) in [
        (ListFormat::BRACES, "{", "}"),
        (ListFormat::PARENTHESIS, "(", ")"),
        (ListFormat::ANGLE_BRACKETS, "<", ">"),
        (ListFormat::SQUARE_BRACKETS, "[", "]"),
    ] {
        assert_eq!(
            (format.opening_bracket(), format.closing_bracket()),
            (open, close)
        );
        let _ = format.opening_bracket_requires_semi_commit();
    }
}
