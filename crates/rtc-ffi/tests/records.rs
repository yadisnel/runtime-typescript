//! The records of `rt::export`, and what a compiler makes of wrong ones.

use rtc_ffi::records::{Enum, Exports, Field, Runs, Wrong, read};
use rtc_ffi::types::{Number, Type};

/// The records of the crate of the tests of `rt-export`.
const CALLS: &str = include_str!("calls.records");

fn exports(text: &str) -> Exports {
    read(text).expect("records")
}

#[test]
fn a_crate_says_its_functions_and_its_types() {
    let exports = exports(CALLS);
    let function = |name: &str| exports.functions.iter().find(|one| one.name == name).expect("a function");
    let thumbnail = function("thumbnail_later");
    let field = |name: &str, ty| Field { name: name.to_owned(), ty, doc: String::new() };
    let params = [field("png", Type::Bytes), field("name", Type::Text), field("width", Type::Number(Number::U32))];
    assert_eq!((thumbnail.params.as_slice(), &thumbnail.result), (params.as_slice(), &Type::Bytes));
    assert_eq!((thumbnail.runs, thumbnail.fails), (Runs::OnPool, true));
    assert!(function("every_number").is_nocapture);
    assert_eq!((function("size_of").runs, function("add").runs), (Runs::InTurns, Runs::Directly));
    assert_eq!(function("found").result, Type::Option(Box::new(Type::Number(Number::U32))));
    assert_eq!(exports.structs[0].fields[0].doc, "In pixels.");
    assert_eq!(exports.enums.iter().map(Enum::is_plain).collect::<Vec<_>>(), [false, true]);
}

#[test]
fn a_crate_of_another_version_is_told_apart() {
    assert_eq!(read("(records 2)\n"), Err(Wrong::Version("2".to_owned())));
}

#[test]
fn a_wrong_line_is_told() {
    assert_eq!(read(""), Err(Wrong::Line(1)));
    for wrong in ["(fn)", "(fn a (params))", "(fn a (params (b nothing)) (result i32))", "(union A)", "fn", "(enum A)"]
    {
        assert_eq!(read(&format!("(records 1)\n(struct A (fields))\n{wrong}\n")), Err(Wrong::Line(3)), "{wrong}");
    }
}

#[test]
fn a_type_that_the_crate_does_not_export_is_told_with_the_item_that_names_it() {
    let missing = |item: &str| {
        assert_eq!(read(&format!("(records 1)\n{item}\n")), Err(Wrong::Type("a".to_owned(), "B".to_owned())), "{item}");
    };
    missing("(fn a (params (b (list (named B)))) (result unit))");
    missing("(fn a (params) (result (option (named B))))");
    missing("(struct a (fields (b (named B))))");
    missing("(enum a (variants (unit C) (value D (named B))))");
}
