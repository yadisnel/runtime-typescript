//! What a type asks of a value that the program knows nothing of: the kinds, the refinements and the
//! types that no value can be validated against.

use std::collections::HashMap;

use rtc_analysis::subst::parameters;
use rtc_analysis::text_forms::{TextField, text_fields, text_forms};
use rtc_analysis::validated::{Asked, Kind, Refinements, asked, is_primitive, reached};
use rtc_syntax::parse::{FileKind, parse_file};
use rtc_types::intern::{Interner, TypeId};
use rtc_types::ir::Program;
use rtc_types::{File, Linked, check_linked};

mod support;

use support::program;

/// The native types.
const ENVIRONMENT: &str = include_str!("../../rt-project/templates/new/rt-env.d.ts");

const DECLARED: &str = "
interface Point { x: number; y?: number; }
type Tree = { name: string; inside: Tree[] };
class Animal { name = \"\"; }
enum Colour { Red = \"red\", Blue = \"blue\" }
enum Level { Low = 1 }
type Min<N extends number> = { readonly __min?: N };
type Max<N extends number> = { readonly __max?: N };
type MinLength<N extends number> = { readonly __minLength?: N };
type MaxLength<N extends number> = { readonly __maxLength?: N };
type Pattern<R extends string> = { readonly __pattern?: { readonly [pattern in R]: true } };
type Format<R extends string> = { readonly __format?: R };
type Custom<R extends string> = { readonly __custom?: { readonly [name in R]: true } };
type Trim = { readonly __trim?: true };
type Integer = { readonly __integer?: true };
";

/// Does something with the type written as `ty`.
fn with<R>(ty: &str, run: impl FnOnce(&Program, &mut Interner, TypeId) -> R) -> R {
    let text = format!("{DECLARED}export function take(subject: {ty}): void {{}}\n");
    let module = parse_file(text.as_bytes(), FileKind::Ts).program;
    let file = File { name: "main.ts", text: &text };
    let checked = check_linked(vec![Linked { file, module, imports: HashMap::new() }], ENVIRONMENT).link();
    assert_eq!(checked.diagnostics, [], "{ty} has errors");
    let program = checked.program;
    let mut types = program.types.clone();
    let ty = program.symbols.iter().find(|symbol| symbol.name == "subject").expect("the parameter").ty;
    run(&program, &mut types, ty)
}

fn of(ty: &str) -> Asked {
    with(ty, asked).unwrap_or_else(|_| panic!("{ty} can be validated"))
}

/// How many types `ty` reaches, or the one that no value is validated against.
fn inside(ty: &str) -> Result<usize, String> {
    with(ty, |program, types, id| {
        reached(program, types, id).map(|all| all.len()).map_err(|wrong| types.display(wrong))
    })
}

#[test]
fn each_type_has_its_kind() {
    let kinds = [
        ("unknown", Kind::Unknown),
        ("null", Kind::Null),
        ("undefined", Kind::Undefined),
        ("boolean", Kind::Boolean),
        ("number", Kind::Number),
        ("string", Kind::Text),
        ("\"a\"", Kind::TextLiteral("a".to_owned())),
        ("2", Kind::NumberLiteral(2.0_f64.to_bits())),
        ("true", Kind::BooleanLiteral(true)),
        ("Level.Low", Kind::NumberLiteral(1.0_f64.to_bits())),
        ("Colour.Blue", Kind::TextLiteral("blue".to_owned())),
    ];
    for (ty, kind) in kinds {
        let is_literal = ty.starts_with(['"', '2', 't', 'L', 'C']);
        assert_eq!((kind.is_literal(), kind.is_nested()), (is_literal, false), "{ty}");
        assert_eq!(of(ty).kind, kind, "{ty}");
    }
    assert!(matches!(of("i32").kind, Kind::Native(_)));
    assert!(matches!(of("Colour").kind, Kind::Union(members) if members.len() == 2));
    let nested = ["string[]", "[string, number]", "Point"].map(|ty| of(ty).kind);
    assert!(nested.iter().all(|kind| kind.is_nested() && !kind.is_literal()));
    assert!(matches!(&nested[2], Kind::Object(properties) if properties.len() == 2));
}

#[test]
fn the_brands_give_the_refinements() {
    let number = of("number & Min<1> & Max<9> & Integer").refinements;
    assert_eq!(number, Refinements { min: Some(1.0), max: Some(9.0), integer: true, ..Refinements::default() });
    let text = of("string & MinLength<1> & MaxLength<5> & Pattern<\"^a\"> & Trim").refinements;
    let patterns = vec!["^a".to_owned()];
    let wanted = Refinements { min_length: Some(1.0), max_length: Some(5.0), patterns, trim: true, ..number.clone() };
    assert_eq!(text, Refinements { min: None, max: None, integer: false, ..wanted });
    let named = of("string & Format<\"uuid\"> & Custom<\"mine\">").refinements;
    assert_eq!((named.formats, named.custom), (vec!["uuid".to_owned()], vec!["mine".to_owned()]));
    assert!(of("Point").refinements.is_empty() && !number.is_empty());
    let several = of("string & Pattern<\"^a\"> & Pattern<\"b$\"> & Custom<\"one\"> & Custom<\"two\">").refinements;
    assert_eq!(several.patterns, ["^a", "b$"]);
    assert_eq!(several.custom, ["one", "two"]);
    // A limit that is no literal says nothing that can be checked, nor do two of one name.
    for ty in ["number & Min<number>", "number & Min<0> & Min<18>", "string & Format<\"uuid\"> & Format<\"email\">"] {
        assert!(inside(ty).is_err(), "{ty}");
    }
}

#[test]
fn a_type_that_holds_itself_is_reached_once() {
    assert_eq!(inside("Tree"), Ok(3));
    // The tuple, `Point`, `number`, the union and `null`.
    assert_eq!(inside("[Point, Point | null]"), Ok(5));
}

#[test]
fn no_value_is_validated_against_some_types() {
    let wrong = ["() => void", "Animal", "bigint", "symbol", "Map<string, number>", "[string, ...number[]]"];
    for ty in wrong {
        assert!(inside(ty).is_err(), "{ty}");
        assert!(inside(&format!("{{ held: ({ty})[] }}")).is_err(), "{ty}");
    }
}

/// The names of the properties of `ty` with `?` for one that may be missing and `[]` for a list, or the property with a
/// type that no text gives.
fn fields(ty: &str) -> Result<String, String> {
    let shown = |field: TextField| {
        let marks = [(field.is_list, "[]"), (field.is_optional, "?")];
        let marks = marks.into_iter().filter(|(has, _)| *has).map(|(_, mark)| mark);
        std::iter::once(field.name.as_str()).chain(marks).collect::<String>()
    };
    with(ty, |program, types, id| match text_fields(program, types, id) {
        Ok(fields) => Ok(fields.into_iter().map(shown).collect::<Vec<_>>().join(" ")),
        Err(wrong) => Err(format!("{}: {}", wrong.name, types.display(wrong.ty))),
    })
}

#[test]
fn a_type_of_texts_has_its_names() {
    let written =
        "{ id: i64; to?: string; on: boolean | undefined; tags: string[]; at?: Level[]; some: string | u8[] }";
    assert_eq!(fields(written), Ok("id to? on? tags[] at[]? some[]".to_owned()));
    assert_eq!(fields("{ size: number & Min<1>; state: \"a\" | 2 | Colour }"), Ok("size state".to_owned()));
}

#[test]
fn a_type_without_names_asks_no_text() {
    assert_eq!(fields("object"), Ok(String::new()));
}

#[test]
fn a_type_that_no_text_gives_is_told_with_its_property() {
    let wrong = [
        ("{ id: i32; at: Point }", "at: Point"),
        ("{ note: string | null }", "note: null"),
        ("{ any?: unknown }", "any: unknown"),
        ("{ none: undefined }", "none: undefined"),
        ("{ run: () => void }", "run: () => void"),
        ("{ pair: [string, string] }", "pair: [string, string]"),
        ("{ rows: string[][] }", "rows: string[]"),
        ("{ holes: (string | undefined)[] }", "holes: string | undefined"),
        ("{ lists: string[] | u8[] }", "lists: u8[]"),
        ("string[]", ": string[]"),
        ("bigint", ": bigint"),
        ("() => void", ": () => void"),
    ];
    for (ty, expected) in wrong {
        assert_eq!(fields(ty), Err(expected.to_owned()), "{ty}");
    }
}

#[test]
fn any_text_is_tried_last() {
    let kinds = with("string | u8 | true", |program, types, id| text_forms(program, types, id).expect("texts").scalars);
    let kinds: Vec<Kind> = kinds.into_iter().map(|one| one.kind).collect();
    assert!(matches!(&kinds[..], [_, _, Kind::Text]), "{kinds:?}");
}

#[test]
fn a_value_with_a_brand_is_no_object() {
    for (ty, wanted) in [("string & Trim", true), ("Colour.Red", true), ("Point", false), ("number", true)] {
        assert_eq!(with(ty, |_, types, id| is_primitive(types, id)), wanted, "{ty}");
    }
}

#[test]
fn a_type_parameter_that_only_a_guard_names_is_found() {
    let program = program(&[(
        "main.ts",
        "export function pick<T>(value: unknown, test: (v: unknown) => v is T): boolean {\n  return test(value);\n}\n",
    )]);
    let ty = program.symbols.iter().find(|symbol| symbol.name == "test").expect("the parameter").ty;
    let names: Vec<String> = parameters(&program.types, ty).into_iter().map(|(_, name)| name).collect();
    assert_eq!(names, ["T"]);
}
