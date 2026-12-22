//! The walk visits the type arguments wherever a program writes them, so that a rule sees the types inside.

use rtc_swc::ast::{TsKeywordTypeKind, TsType};
use rtc_syntax::parse::{FileKind, parse_file};
use rtc_syntax::walk::{self, Visit};

/// How many times `bigint` is written in the types of a program.
#[derive(Default)]
struct Bigints(usize);

impl<'a> Visit<'a> for Bigints {
    fn ts_type(&mut self, ty: &'a TsType) {
        if matches!(ty, TsType::TsKeywordType(word) if word.kind == TsKeywordTypeKind::TsBigIntKeyword) {
            self.0 += 1;
        }
        walk::walk_type(self, ty);
    }
}

fn bigints(text: &str) -> usize {
    let parsed = parse_file(text.as_bytes(), FileKind::Tsx);
    assert!(parsed.diagnostics.is_empty(), "{text}: {:?}", parsed.diagnostics);
    let mut found = Bigints::default();
    walk::walk_module(&mut found, parsed.program.as_ref().expect("a program"));
    found.0
}

#[test]
fn the_type_arguments_of_calls_are_visited() {
    assert_eq!(bigints("f<bigint>(1);\n"), 1);
    assert_eq!(bigints("new Box<bigint>(1);\n"), 1);
    assert_eq!(bigints("tag<bigint>`text`;\n"), 1);
}

#[test]
fn the_type_arguments_of_optional_calls_are_visited() {
    assert_eq!(bigints("f?.<bigint>(1);\n"), 1);
    assert_eq!(bigints("a?.f<Map<string, bigint>>(1);\n"), 1);
    assert_eq!(bigints("a?.f<bigint>(1)?.g<bigint>(2);\n"), 2);
}

#[test]
fn the_type_arguments_of_jsx_elements_are_visited() {
    assert_eq!(bigints("const a = <Table<bigint> rows={[]} />;\n"), 1);
    assert_eq!(bigints("const a = <Table<bigint[]> rows={[]}>text</Table>;\n"), 1);
    assert_eq!(bigints("const a = <div><Table<bigint> rows={[]} /></div>;\n"), 1);
}
