//! The text of `type::not-assignable` (007 FR-005): a literal shows as its primitive when the target cannot hold a
//! literal, as the official compiler writes it.

fn messages(text: &str) -> Vec<String> {
    rtc_types::check(&[rtc_types::File { name: "main.ts", text }]).diagnostics.into_iter().map(|d| d.message).collect()
}

#[test]
fn a_literal_shows_as_its_primitive_unless_the_target_holds_literals() {
    let cases = [
        ("export const b: string = 1;\n", "Type 'number' is not assignable to type 'string'."),
        ("export const t: \"a\" = \"b\";\n", "Type '\"b\"' is not assignable to type '\"a\"'."),
        ("export const v: string | boolean = 1;\n", "Type '1' is not assignable to type 'string | boolean'."),
        ("export const e: 1 | 2 = 3;\n", "Type '3' is not assignable to type '1 | 2'."),
        ("export const x: boolean = 1;\n", "Type 'number' is not assignable to type 'boolean'."),
        ("export const z: boolean | \"a\" = 2;\n", "Type '2' is not assignable to type '\"a\" | boolean'."),
        // `null` and `undefined` are left out of the target when one type is left and the source is neither.
        ("export const n: string | undefined = 4;\n", "Type 'number' is not assignable to type 'string'."),
        ("export const m: string | null | undefined = 4;\n", "Type 'number' is not assignable to type 'string'."),
        ("export const o: 1 | undefined = 4;\n", "Type '4' is not assignable to type '1'."),
        ("export const i: string | undefined = null;\n", "Type 'null' is not assignable to type 'string | undefined'."),
        ("export const l: boolean | undefined = 4;\n", "Type '4' is not assignable to type 'boolean | undefined'."),
        (
            "export function f(x: number): void {}\nf(\"z\");\n",
            "Argument of type 'string' is not assignable to parameter of type 'number'.",
        ),
        ("export const w: { k: string } = { k: 1 };\n", "Type 'number' is not assignable to type 'string'."),
        ("export const h = (c: string = 2): string => c;\n", "Type 'number' is not assignable to type 'string'."),
        (
            "export function p<T extends \"x\" | \"y\">(v: T): T {\n  const out: T = \"z\";\n  return out ?? v;\n}\n",
            "Type '\"z\"' is not assignable to type 'T'.",
        ),
        (
            "export function q<T extends string>(): T {\n  const out: T = 5;\n  return out;\n}\n",
            "Type 'number' is not assignable to type 'T'.",
        ),
    ];
    for (text, want) in cases {
        assert_eq!(messages(text), vec![want.to_owned()], "{text}");
    }
}

#[test]
fn union_members_are_written_in_the_official_order() {
    let cases = [
        (
            "export const y: number | boolean | string | undefined | null = {};\n",
            "Type '{}' is not assignable to type 'string | number | boolean | null | undefined'.",
        ),
        (
            "export const a: -1 | 0.5 | 1e3 | \"B\" | \"a\" | \"\" | void = {};\n",
            "Type '{}' is not assignable to type 'void | \"\" | \"B\" | \"a\" | -1 | 0.5 | 1000'.",
        ),
        (
            "enum Color {\n  Red = 2,\n  Blue = 1,\n}\nexport const c: Color.Red | false = {};\n",
            "Type '{}' is not assignable to type 'false | Color.Red'.",
        ),
        (
            "type O2 = { a: 1 };\ntype O1 = { z: 1 };\nexport const o: [1] | O2 | O1 | string[] = {};\n",
            "Type '{}' is not assignable to type 'string[] | O1 | O2 | [1]'.",
        ),
        (
            "export function f<U, T>(): void {\n  const y: U | T | number = {};\n}\n",
            "Type '{}' is not assignable to type 'number | T | U'.",
        ),
    ];
    for (text, want) in cases {
        assert_eq!(messages(text), vec![want.to_owned()], "{text}");
    }
}

#[test]
fn suggestions_follow_the_official_spelling_distance() {
    let cases = [
        (
            "type Flag = `${boolean}-${\"a\" | \"b\"}`;\nexport const flag: Flag = \"true-c\";\n",
            "Type '\"true-c\"' is not assignable to type '\"false-a\" | \"false-b\" | \"true-a\" | \"true-b\"'. Did you mean '\"true-a\"'?",
        ),
        (
            "export const m: \"left\" | \"right\" = \"lfet\";\n",
            "Type '\"lfet\"' is not assignable to type '\"left\" | \"right\"'.",
        ),
        (
            "export function f(x: \"left\" | \"right\"): void {}\nf(\"rigth\");\n",
            "Argument of type '\"rigth\"' is not assignable to parameter of type '\"left\" | \"right\"'.",
        ),
        ("const count = 1;\nexport const a = cuont;\n", "Cannot find name 'cuont'. Did you mean 'count'?"),
        ("const total = 2;\nexport const b = tatal;\n", "Cannot find name 'tatal'. Did you mean 'total'?"),
        ("const total = 2;\nexport const c = Total;\n", "Cannot find name 'Total'. Did you mean 'total'?"),
        ("const total = 2;\nexport const d = tetel;\n", "Cannot find name 'tetel'."),
    ];
    for (text, want) in cases {
        assert_eq!(messages(text), vec![want.to_owned()], "{text}");
    }
}

#[test]
fn a_star_export_of_an_export_assignment_is_reported_at_the_module() {
    let files = [
        rtc_types::File { name: "assigned.ts", text: "export = {};\n" },
        rtc_types::File {
            name: "main.ts",
            text: "export * as named from \"./assigned\";\nexport * from \"./assigned\";\n",
        },
    ];
    let found: Vec<(u32, u32)> = rtc_types::check(&files)
        .diagnostics
        .into_iter()
        .filter(|d| d.official == 2498)
        .map(|d| (d.start, d.end))
        .collect();
    assert_eq!(found, vec![(23, 35), (51, 63)]);
}

#[test]
fn a_type_keeps_the_name_it_was_declared_with() {
    let types = "interface A { a: string }\ntype B = A;\ntype U = \"p\" | \"q\";\ntype V = U;\ntype N = number;\n\
        type L = \"lit\";\nenum E { X, Y }\ntype M = E.X;\nclass C { z = 1; }\ntype D = C;\n";
    let cases = [
        ("B = 1", "Type 'number' is not assignable to type 'A'."),
        ("U = 1", "Type '1' is not assignable to type 'U'."),
        ("V = 1", "Type '1' is not assignable to type 'U'."),
        ("N = \"\"", "Type 'string' is not assignable to type 'number'."),
        ("L = 1", "Type '1' is not assignable to type '\"lit\"'."),
        ("M = \"\"", "Type '\"\"' is not assignable to type 'E.X'."),
        ("E = \"\"", "Type '\"\"' is not assignable to type 'E'."),
        ("D = 1", "Type 'number' is not assignable to type 'C'."),
    ];
    for (declared, want) in cases {
        assert_eq!(messages(&format!("{types}export const v: {declared};\n")), [want], "{declared}");
    }
}

#[test]
fn a_misspelt_type_is_told_the_closest_one() {
    let types = "interface Abcd { a: string }\ninterface Other { a: string }\n";
    let cases = [
        ("function f<Item>(a: Itm): void {}", "Cannot find name 'Itm'. Did you mean 'Item'?"),
        ("type T = strng;", "Cannot find name 'strng'. Did you mean 'string'?"),
        ("type T = Strng;", "Cannot find name 'Strng'. Did you mean 'String'?"),
        ("type T = Prmise<number>;", "Cannot find name 'Prmise'. Did you mean 'Promise'?"),
        ("type T = Recrd<string, number>;", "Cannot find name 'Recrd'. Did you mean 'Record'?"),
        ("type T = Mpa<string, number>;", "Cannot find name 'Mpa'."),
        ("type T = Abc;", "Cannot find name 'Abc'. Did you mean 'Abcd'?"),
        // The scope nearest to the name has the last word, whatever is closer outside it.
        ("function f<Othar>(a: Othr): void {}", "Cannot find name 'Othr'. Did you mean 'Othar'?"),
        ("type T = u46;", "Cannot find name 'u46'."),
    ];
    for (declared, want) in cases {
        assert_eq!(messages(&format!("{types}export {declared}\n")), [want], "{declared}");
    }
}

/// `VoidFunction` is the type of every function without parameters and result. The library gives it that name, and the
/// program that wrote the call reads the call.
#[test]
fn a_function_type_of_the_library_names_no_other() {
    let text = "export const held = new WeakRef({});\nconst f: () => void = () => {};\nexport const n: number = f;\n";
    let found = rtc_types::check(&[rtc_types::File { name: "main.ts", text }]).diagnostics;
    let messages: Vec<&str> = found.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(messages, ["Type '() => void' is not assignable to type 'number'."]);
}

#[test]
fn a_type_that_the_program_writes_has_no_name_of_the_library() {
    // `PublicKeyCredentialEntity` has the same members.
    let text = "export const n: number = { name: \"a\" } as { name: string };\n";
    assert_eq!(messages(text), ["Type '{ name: string; }' is not assignable to type 'number'."]);
    let own = "interface Own { name: string }\nexport const n: number = { name: \"a\" } as Own;\n";
    assert_eq!(messages(own), ["Type 'Own' is not assignable to type 'number'."]);
}
