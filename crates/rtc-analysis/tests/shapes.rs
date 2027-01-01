//! Shapes (`contracts/layouts.md`): the order of the fields, inheritance, presence bits, the
//! ids structurally identical types share, and how a member is reached through a type.

use std::collections::{BTreeSet, HashMap};

use rtc_analysis::layout::{Absence, FieldSpec, Layout};
use rtc_analysis::model::Model;
use rtc_analysis::repr::Repr;
use rtc_analysis::shapes::{FieldAccess, ShapeId, Shapes};
use rtc_syntax::parse::{FileKind, parse_file};
use rtc_types::intern::{Interner, Type, TypeId, well_known};
use rtc_types::ir::Program;
use rtc_types::{File, Linked, check_linked};

mod support;

use support::program;

/// The type of the binding `name`.
fn type_of(program: &Program, name: &str) -> TypeId {
    program.symbols.iter().find(|s| s.name == name).expect("the binding").ty
}

/// The fields of a shape: `name@offset`, with `?byte.bit` for a presence bit and `?` for one that is absent as
/// `undefined`; then the size.
fn fields(shapes: &Shapes, id: ShapeId) -> String {
    let layout = &shapes.shapes[id].layout;
    let mut out: Vec<String> = Vec::new();
    for field in &layout.fields {
        let presence = match (field.presence, field.absence) {
            (Some(p), _) => format!("?{}.{}", p.offset, p.bit),
            (None, Absence::Undefined) => "?".to_owned(),
            (None, _) => String::new(),
        };
        out.push(format!("{}@{}{presence}", field.name, field.offset));
    }
    format!("{} size {}", out.join(" "), layout.size)
}

fn shape_of(text: &str, name: &str) -> String {
    let program = program(&[("main.ts", text)]);
    let mut types = program.types.clone();
    let mut shapes = Shapes::default();
    let id = shapes.of_type(&mut types, type_of(&program, name)).expect("a shape");
    fields(&shapes, id)
}

/// The shapes of every literal and every class of a program without generics, and its types.
fn shapes(program: &Program) -> (Model<'_>, Interner, Shapes) {
    let model = Model::new(program);
    let mut types = program.types.clone();
    let mut shapes = Shapes::default();
    // The initializer of an unused module binding is kept apart, so both lists are read.
    for (file, literal, object) in model.uses.iter().chain(model.binding_uses.values()).flat_map(|u| &u.objects) {
        shapes.of_literal(&model, &mut types, (*file, literal, object), &Vec::new());
    }
    for class in 0..model.classes.len() {
        shapes.of_class(&model, &mut types, class, &Vec::new());
    }
    (model, types, shapes)
}

fn class_fields(text: &str, name: &str) -> String {
    let program = program(&[("main.ts", text)]);
    let (_, _, shapes) = shapes(&program);
    let class = program.classes.iter().position(|c| c.name == name).expect("the class");
    let id = shapes.classes[&(class, Vec::new())];
    let vtable = if shapes.shapes[id].layout.vtable { "vtable " } else { "" };
    format!("{vtable}{}", fields(&shapes, id))
}

fn spec(name: &str, repr: Repr) -> FieldSpec {
    FieldSpec { name: name.to_owned(), repr, absence: Absence::Never }
}

#[test]
fn the_layout_of_the_first_scenario_of_010() {
    let level = vec![spec("id", Repr::I64), spec("name", Repr::Pointer), spec("active", Repr::Bool)];
    let layout = Layout::new(&[level], false);
    let offsets: Vec<u32> = layout.fields.iter().map(|f| f.offset).collect();
    assert_eq!((offsets, layout.size, layout.align), (vec![8, 16, 24], 32, 8));
    assert_eq!(layout.field("active").map(|f| f.offset), Some(24));
    assert_eq!(layout.field("other"), None);
}

#[test]
fn every_representation_has_the_size_and_alignment_of_the_contract() {
    let optional = |repr| Repr::Optional(Box::new(repr));
    for (repr, expected) in [
        (Repr::Bool, (1, 1)),
        (Repr::U8, (1, 1)),
        (Repr::I32, (4, 4)),
        (Repr::U32, (4, 4)),
        (Repr::F32, (4, 4)),
        (Repr::I64, (8, 8)),
        (Repr::U64, (8, 8)),
        (Repr::F64, (8, 8)),
        (Repr::Pointer, (8, 8)),
        (Repr::BigInt, (8, 8)),
        (Repr::Decimal, (16, 16)),
        (Repr::Closure, (16, 8)),
        (Repr::Any, (24, 8)),
        (optional(Repr::Bool), (2, 1)),
        (optional(Repr::I32), (8, 4)),
        (optional(Repr::F64), (16, 8)),
        (optional(Repr::Decimal), (32, 16)),
        (Repr::Union(vec![Repr::Bool, Repr::I32]), (16, 8)),
        (Repr::Union(vec![Repr::F64, Repr::Closure]), (24, 8)),
        (Repr::Union(vec![Repr::Bool, optional(Repr::Decimal)]), (16, 8)),
        (Repr::Union(Vec::new()), (8, 8)),
    ] {
        assert_eq!(repr.layout(), expected, "{repr:?}");
    }
    let decimal = Layout::new(&[vec![spec("a", Repr::Bool), spec("b", Repr::Decimal)]], false);
    assert_eq!((decimal.fields[1].offset, decimal.size, decimal.align), (16, 32, 16));
}

#[test]
fn the_representation_of_a_type_follows_its_members() {
    let text = concat!(
        "enum Level { Low = 1, High = 2 }\nenum Tag { A = \"a\", B = \"b\" }\n",
        "declare const a: string | null | undefined;\ndeclare const b: number | undefined;\n",
        "declare const c: string | number;\ndeclare const d: number | boolean | null;\n",
        "declare const e: \"x\" | \"y\";\ndeclare const f: () => void;\ndeclare const g: (() => void) | null;\n",
        "declare const h: unknown;\ndeclare const i: bigint;\ndeclare const j: Level;\ndeclare const k: Tag;\n",
        "declare const l: null;\ndeclare const m: 1 | 2;\ndeclare const n: true;\ndeclare const o: number[];\n",
        "export { a, b, c, d, e, f, g, h, i, j, k, l, m, n, o };\n",
    );
    let program = program(&[("main.ts", text)]);
    let optional = |repr| Repr::Optional(Box::new(repr));
    for (name, expected) in [
        ("a", Repr::Pointer),
        ("b", optional(Repr::F64)),
        ("c", Repr::Union(vec![Repr::F64, Repr::Pointer])),
        ("d", Repr::Union(vec![Repr::Bool, Repr::F64, Repr::Pointer])),
        ("e", Repr::Pointer),
        ("f", Repr::Closure),
        ("g", optional(Repr::Closure)),
        ("h", Repr::Any),
        ("i", Repr::BigInt),
        ("j", Repr::F64),
        ("k", Repr::Pointer),
        ("l", Repr::Pointer),
        ("m", Repr::F64),
        ("n", Repr::Bool),
        ("o", Repr::Pointer),
    ] {
        assert_eq!(Repr::of(&program.types, type_of(&program, name)), expected, "{name}");
    }
}

#[test]
fn fields_keep_their_declaration_order_with_natural_alignment() {
    let text = "interface User { name: string; active: boolean; admin: boolean; age: number }\ndeclare const user: User;\nexport { user };\n";
    assert_eq!(shape_of(text, "user"), "name@8 active@16 admin@17 age@24 size 32");
    let tuple = "declare const pair: [boolean, string];\nexport { pair };\n";
    assert_eq!(shape_of(tuple, "pair"), "0@8 1@16 size 24");
    let generic = "interface Box<T> { full: boolean; value: T }\ndeclare const box: Box<string>;\nexport { box };\n";
    assert_eq!(shape_of(generic, "box"), "full@8 value@16 size 24");
}

#[test]
fn values_without_fields_have_no_shape() {
    let mut types = Interner::default();
    let mut shapes = Shapes::default();
    let array = types.intern(Type::Array { element: well_known::NUMBER, readonly: false });
    assert_eq!(shapes.of_type(&mut types, array), None);
    assert_eq!(shapes.of_type(&mut types, well_known::STRING), None);
}

#[test]
fn optional_fields_have_a_presence_bit_unless_undefined_says_it() {
    let text = concat!(
        "interface Item { a?: number; name?: string; b?: boolean; note?: string | undefined; id: number }\n",
        "declare const item: Item;\nexport { item };\n",
    );
    assert_eq!(shape_of(text, "item"), "a@16?8.0 name@24? b@32?8.1 note@40?8.2 id@48 size 56");
    let many = (0..9).map(|i| format!("f{i}?: boolean")).collect::<Vec<_>>().join("; ");
    let text = format!("declare const many: {{ {many} }};\nexport {{ many }};\n");
    let shape = shape_of(&text, "many");
    assert!(shape.starts_with("f0@10?8.0 f1@11?8.1"), "{shape}");
    assert!(shape.contains("f8@18?9.0"), "{shape}");
}

#[test]
fn a_class_lays_its_fields_after_those_of_its_base() {
    let text = concat!(
        "class Base { flag = true; #secret = \"\"; static count = 0 }\n",
        "class Middle extends Base { extra?: number; constructor(readonly tag: string, public size?: number, protected on = false) { super(); } }\n",
        "class Leaf extends Middle { override flag = false; accessor level = 1; \"quoted\" = 2 }\nexport { Leaf };\n",
    );
    assert_eq!(class_fields(text, "Base"), "flag@8 #secret@16 size 24");
    // The constructor writes `undefined` in `size` when the call leaves it out, so the field has room for its tag.
    assert_eq!(class_fields(text, "Middle"), "flag@8 #secret@16 extra@32?24.0 tag@40 size@48?24.1 on@64 size 72");
    assert_eq!(
        class_fields(text, "Leaf"),
        "flag@8 #secret@16 extra@32?24.0 tag@40 size@48?24.1 on@64 level@72 quoted@80 size 88"
    );
}

#[test]
fn an_error_has_the_fields_the_runtime_gives_it() {
    let text = "class Status extends Error { status = 1 }\nexport const s = [new Status(), new SuppressedError(Error(), Error())];\n";
    let common = "vtable name@24 message@32 cause@40?16.0 code@64? @trace@72";
    assert_eq!(class_fields(text, "Error"), format!("{common} size 80"));
    assert_eq!(class_fields(text, "Status"), format!("{common} status@80 size 88"));
    assert_eq!(class_fields(text, "SuppressedError"), format!("{common} error@80 suppressed@88 size 96"));
}

#[test]
fn a_tree_with_an_overridden_method_has_vtable_pointers_in_every_class() {
    let text = concat!(
        "class A { x = 1 }\nclass B extends A { m(): number { return 1; } }\n",
        "class C extends B { override m(): number { return 2; } }\nclass Alone { y = 1; m(): number { return 3; } }\n",
        "export { C, Alone };\n",
    );
    assert_eq!(class_fields(text, "A"), "vtable x@16 size 24");
    assert_eq!(class_fields(text, "C"), "vtable x@16 size 24");
    assert_eq!(class_fields(text, "Alone"), "y@8 size 16");
}

#[test]
fn structurally_identical_types_share_a_shape() {
    let text = concat!(
        "interface A { x: number; s: string }\ninterface B { x: number; s: { n: number } }\ninterface C { s: string; x: number }\n",
        "class K { x = 1; s = \"\" }\n",
        "const a: A = { x: 1, s: \"\" };\nconst b: B = { x: 1, s: { n: 1 } };\nconst c: { s: string; y: number } = { s: \"\", y: 1 };\n",
        "const d: A = { s: \"\", x: 1 };\nexport { a, b, c, d, K };\n",
    );
    let program = program(&[("main.ts", text)]);
    let (_, _, shapes) = shapes(&program);
    let ids: Vec<ShapeId> = shapes.literals.values().copied().collect();
    assert_ne!(ids[0], ids[1], "a text and an object take the same bytes and are two types");
    assert_ne!(ids[0], ids[3]);
    let class = *shapes.classes.values().next().expect("the class");
    assert!(!ids.contains(&class), "a class has a shape of its own");
    assert_eq!(fields(&shapes, ids[0]), "x@8 s@16 size 24");
    assert_eq!(fields(&shapes, ids[4]), "s@8 x@16 size 24", "a literal has the order it writes its keys in");
}

#[test]
fn a_field_that_may_hold_a_primitive_or_a_function_keeps_its_shape_apart() {
    let text = concat!(
        "class K { x = 1; }\ninterface Point { x: number }\nconst text: { v: string; n: number } = { v: \"\", n: 1 };\n",
        "const point: { v: Point; n: number } = { v: { x: 1 }, n: 1 };\nconst sized: { v: { length: number }; n: number } = { v: \"\", n: 1 };\n",
        "const both: { v: object & { x: number }; n: number } = { v: { x: 1 }, n: 1 };\n",
        "const wide: { v: object; n: number } = { v: [], n: 1 };\nconst shown: { v: { toString(): string }; n: number } = { v: 5, n: 1 };\n",
        "const made: { v: typeof K; n: number } = { v: K, n: 1 };\nconst maker: { v: new () => Point; n: number } = { v: K, n: 1 };\n",
        "export { text, point, sized, both, wide, shown, made, maker };\n",
    );
    let program = program(&[("main.ts", text)]);
    let (_, _, shapes) = shapes(&program);
    let with_both = |id: &&ShapeId| shapes.shapes[**id].properties.iter().any(|p| p.name == "v");
    let ids: Vec<ShapeId> = shapes.literals.values().filter(with_both).copied().collect();
    let [text, point, sized, both, apart @ ..] = ids.as_slice() else { panic!("{ids:?}") };
    let places = |id: &ShapeId| fields(&shapes, *id);
    assert_eq!(point, both, "an object is one with a property more");
    assert!(text != point && text != sized && point != sized, "{ids:?}");
    assert!([text, point, sized].into_iter().all(|id| places(id) == "v@8 n@16 size 24"));
    let wide: Vec<String> = apart.iter().map(places).collect();
    assert_eq!(wide, ["v@8 n@32 size 40", "v@8 n@24 size 32", "v@8 n@24 size 32", "v@8 n@24 size 32"]);
}

#[test]
fn objects_with_functions_of_different_types_have_different_shapes() {
    let text = concat!(
        "const a = { f: (x: number) => x };\nconst b = { f: (x: number) => x + 1 };\n",
        "const c = { f: (x: string) => x };\nconst d: { f?: () => number } = {};\nconst e: { f?: () => string } = {};\n",
        "export { a, b, c, d, e };\n",
    );
    let program = program(&[("main.ts", text)]);
    let (_, _, shapes) = shapes(&program);
    let ids: Vec<ShapeId> = shapes.literals.values().copied().collect();
    assert_eq!(ids.len(), 5);
    assert_eq!(ids[0], ids[1], "one signature");
    assert_ne!(ids[0], ids[2], "another parameter");
    assert_ne!(ids[3], ids[4], "another result");
    assert_eq!(fields(&shapes, ids[0]), fields(&shapes, ids[2]));
}

#[test]
fn a_function_that_does_not_take_every_argument_is_of_another_type() {
    let text = concat!(
        "interface Kept<T> { value: T | null; set: (value: T | PromiseLike<T>) => void }\n",
        "interface Held<T> { value: T | null; set(value: T | string): void }\n",
        "const number: Kept<number> = { value: null, set: () => undefined };\n",
        "const text: Kept<string> = { value: null, set: () => undefined };\n",
        "const method: Held<number> = { value: null, set: () => undefined };\n",
        "export { number, text, method };\n",
    );
    let program = program(&[("main.ts", text)]);
    let (_, types, shapes) = shapes(&program);
    let admitted = |name: &str| shapes.admitted(&types, &[type_of(&program, name)]).len();
    // The parameters of a method relate in either direction, so its type takes the two others.
    assert_eq!((admitted("number"), admitted("text"), admitted("method")), (2, 2, 3));
}

#[test]
fn a_method_that_takes_a_function_relates_its_types_in_either_direction() {
    let text = concat!(
        "class Held<T> { v: T | null = null; set(v: T): void { this.v = v; }\n",
        "  update(f: (v: T | undefined) => T): void { this.v = f(undefined); } }\n",
        "type Answer = (text: string) => string;\n",
        "const few = new Held<() => string>();\nconst all: Held<Answer> = few;\nexport { all, few };\n",
    );
    let program = program(&[("main.ts", text)]);
    let (_, types, shapes) = shapes(&program);
    let admitted = |name: &str| shapes.admitted(&types, &[type_of(&program, name)]).len();
    // No object is made as a `Held<Answer>`: the only one takes functions of no argument.
    assert_eq!((admitted("all"), admitted("few")), (1, 1));
}

#[test]
fn objects_that_hold_lists_tuples_or_promises_of_two_types_have_two_shapes() {
    for (one, other) in [
        ("number[] = []", "string[] = []"),
        ("[number, string] = [1, \"a\"]", "[string, number] = [\"a\", 1]"),
        ("Promise<number> = Promise.resolve(1)", "Promise<string> = Promise.resolve(\"a\")"),
        ("Iterable<number> = [1]", "Iterable<string> = [\"a\"]"),
    ] {
        let text = format!(
            "const a: {one};\nconst b: {other};\nconst c: {one};\nexport const all = [{{ v: a }}, {{ v: b }}, {{ v: c }}];\n"
        );
        let program = program(&[("main.ts", &text)]);
        let (_, _, shapes) = shapes(&program);
        let of_program = shapes.literals.iter().filter(|((node, _), _)| node.file == 0);
        let ids: Vec<ShapeId> = of_program.map(|(_, id)| *id).collect();
        assert_ne!(ids[0], ids[1], "{one} and {other}");
        assert_eq!(ids[0], ids[2], "{one}");
    }
}

#[test]
fn a_step_with_a_value_and_the_last_one_have_two_shapes() {
    let text = concat!(
        "const end: { done: boolean; value: undefined } = { done: true, value: undefined };\n",
        "class Kept { n = 1 }\nconst step: { done: boolean; value: Kept } = { done: false, value: new Kept() };\nexport { end, step };\n",
    );
    let program = program(&[("main.ts", text)]);
    let (_, types, shapes) = shapes(&program);
    let ids: BTreeSet<ShapeId> = shapes.literals.values().copied().collect();
    assert_eq!(ids.len(), 2);
    for name in ["end", "step"] {
        assert_eq!(shapes.admitted(&types, &[type_of(&program, name)]).len(), 1, "{name}");
    }
}

#[test]
fn a_literal_holds_its_accessors_as_functions() {
    let text = concat!(
        "function make(): { n: number } {\n  let kept = \"\";\n  const c: { n: number; label: string; twice: number } = {\n  n: 1,\n",
        "  get label() { return kept; },\n  set label(v: string) { kept = v; },\n  get twice() { return 2; },\n};\n  return c;\n}\nexport { make };\n",
    );
    let program = program(&[("main.ts", text)]);
    let (_, _, shapes) = shapes(&program);
    let id = *shapes.literals.values().next().expect("the literal");
    assert_eq!(fields(&shapes, id), "n@8 get label@16 set label@32 get twice@48 size 64");
}

#[test]
fn a_literal_takes_the_member_of_a_union_it_makes() {
    let text = concat!(
        "type Shape = { kind: \"circle\"; radius: number } | { kind: \"box\"; wide: boolean; high: boolean };\n",
        "const box: Shape = { kind: \"box\", wide: true, high: true };\nexport { box };\n",
    );
    let program = program(&[("main.ts", text)]);
    let (_, _, shapes) = shapes(&program);
    let id = *shapes.literals.values().next().expect("the literal");
    assert_eq!(fields(&shapes, id), "kind@8 wide@16 high@17 size 24");
}

#[test]
fn a_member_is_at_one_place_or_goes_by_the_shape_of_the_object() {
    let text = concat!(
        "interface Point { x: number; y: number }\ninterface Named { x: number; label: string; y: number }\n",
        "const point: Point = { x: 1, y: 2 };\nconst named: Named = { x: 1, label: \"\", y: 2 };\n",
        "const other: { z: number } = { z: 1 };\nexport { point, named, other };\n",
    );
    let program = program(&[("main.ts", text)]);
    let (_, types, shapes) = shapes(&program);
    let point = type_of(&program, "point");
    let FieldAccess::Fixed(x) = shapes.access(&types, point, "x") else { panic!("x is at one place") };
    assert_eq!(x.offset, 8);
    let FieldAccess::ByShape(y) = shapes.access(&types, point, "y") else { panic!("y has two places") };
    let offsets: Vec<u32> = y.iter().map(|(_, f)| f.offset).collect();
    assert_eq!(offsets, [16, 24]);
    assert_eq!(shapes.access(&types, type_of(&program, "named"), "y"), FieldAccess::Fixed(y[1].1.clone()));
    assert_eq!(shapes.access(&types, point, "toString"), FieldAccess::None);
}

#[test]
fn an_optional_field_written_through_a_wider_type_gets_a_place() {
    let text = concat!(
        "interface Item { id: number; weight?: number }\nconst small = { id: 1 };\nconst item: Item = small;\n",
        "const apart = { name: \"\" };\nexport { item, apart };\n",
    );
    let program = program(&[("main.ts", text)]);
    let (_, mut types, mut shapes) = shapes(&program);
    let item = type_of(&program, "item");
    assert_eq!(shapes.access(&types, item, "weight"), FieldAccess::None);
    shapes.add_optional(&mut types, item, "weight", well_known::NUMBER);
    let small = *shapes.literals.values().next().expect("the literal");
    assert_eq!(fields(&shapes, small), "id@8 weight@24?16.0 size 32");
    assert!(matches!(shapes.access(&types, item, "weight"), FieldAccess::Fixed(_)));
    shapes.add_optional(&mut types, item, "weight", well_known::NUMBER);
    assert_eq!(shapes.shapes[small].layout.fields.len(), 2);
}

/// The program of `text`, which names the native types.
fn native_program(text: &str) -> Program {
    const ENVIRONMENT: &str = include_str!("../../rt-project/templates/new/rt-env.d.ts");
    let module = parse_file(text.as_bytes(), FileKind::Ts).program;
    let file = File { name: "main.ts", text };
    let checked = check_linked(vec![Linked { file, module, imports: HashMap::new() }], ENVIRONMENT).link();
    assert_eq!(checked.diagnostics, [], "the program has type errors");
    checked.program
}

#[test]
fn an_object_has_the_property_asked_for_when_its_number_fits() {
    let text = concat!(
        "class Long { length: i64 = 1; id = 1 }\nclass Short { name = \"\"; length: i32 = 1 }\n",
        "interface OfShort { length: i32 }\ninterface OfLong { length: i64 }\ninterface OfAny { length: number }\n",
        "export function take(short: OfShort, long: OfLong, any: OfAny): void {}\nexport { Long, Short };\n",
    );
    let program = native_program(text);
    let (_, types, shapes) = shapes(&program);
    let places = |name| shapes.places(&shapes.admitted(&types, &[type_of(&program, name)]), &["length"]).0.len();
    assert_eq!(["short", "long", "any"].map(places), [1, 2, 1]);
}

#[test]
fn a_private_field_is_of_its_class_only() {
    let text = concat!(
        "class A { private k = 1; v = 1 }\nclass B { private k = 1; w = 1; v = 1 }\n",
        "const a = new A();\nconst anything: unknown = a;\nexport { a, anything, B };\n",
    );
    let program = program(&[("main.ts", text)]);
    let (_, types, shapes) = shapes(&program);
    assert!(matches!(shapes.access(&types, type_of(&program, "a"), "v"), FieldAccess::Fixed(_)));
    assert!(matches!(shapes.access(&types, type_of(&program, "anything"), "v"), FieldAccess::ByShape(_)));
}

#[test]
fn an_optional_field_has_one_place_in_a_class_and_in_those_that_extend_it() {
    let text = concat!(
        "interface Link { next?: Link }\ninterface Sized { size: number; next?: Link }\n",
        "class Base { flag = true }\nclass Middle extends Base { size = 1 }\nclass Leaf extends Middle { name = \"\" }\n",
        "class Apart { next = 1 }\nclass Root { flag = 1 }\nclass Walk extends Root { next(): void {} }\nclass Status extends Error { status = 1 }\n",
        "export function take(link: Link, sized: Sized): void {}\nexport { Leaf, Apart, Status, Walk };\n",
    );
    let program = program(&[("main.ts", text)]);
    let (_, mut types, mut shapes) = shapes(&program);
    let shown = |shapes: &Shapes| {
        ["Base", "Middle", "Leaf", "Apart", "Error", "Root", "Walk", "Status"].map(|name| {
            let class = program.classes.iter().position(|c| c.name == name).expect("the class");
            let id = shapes.classes[&(class, Vec::new())];
            assert_eq!(
                shapes.shapes[id].properties.iter().filter(|p| p.name == "next" && p.optional).count() == 1,
                fields(shapes, id).contains(" next@"),
                "{name}"
            );
            fields(shapes, id)
        })
    };
    let before = shown(&shapes);
    let [link, sized] = ["link", "sized"].map(|name| type_of(&program, name));
    shapes.add_written(&mut types, sized, "next", None);
    let [base, middle, leaf, ..] = shown(&shapes);
    assert_eq!(base, before[0], "it has no `size`");
    assert_eq!(middle, "flag@8 size@16 next@24? size 32");
    assert_eq!(leaf, "flag@8 size@16 next@24? name@32 size 40");
    // The type that takes every class moves the field to the first one.
    shapes.add_written(&mut types, link, "next", None);
    let [base, middle, leaf, .., status] = shown(&shapes);
    assert_eq!(base, "flag@8 next@16? size 24");
    assert_eq!(middle, "flag@8 next@16? size@24 size 32");
    assert_eq!(leaf, "flag@8 next@16? size@24 name@32 size 40");
    // One has a field of that name, the runtime makes the errors, and the field would hide a method.
    assert_eq!(shown(&shapes)[3..7], before[3..7]);
    assert!(status.ends_with("status@80 next@88? size 96"), "{status}");
}
