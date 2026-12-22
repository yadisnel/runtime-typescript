//! The names of the environment (003 FR-025): every module sees them, unless it declares them.

use std::collections::HashMap;

use rtc_syntax::parse::{FileKind, parse_file};
use rtc_types::{Checked, File, Linked, check, check_linked};

const ENVIRONMENT: &str = "type size = number;\ntype Item<T> = T extends (infer U)[] ? U : T;\n\
    interface Context<P extends object = {}> { readonly params: P }\ninterface Settings { readonly mode: \"a\" | \"b\" }\n\
    declare const settings: Settings;\ndeclare function twice<T>(f: () => T): T;\n";

/// A module: its name, its text and the place of the module each specifier leads to.
type Module<'a> = (&'a str, &'a str, &'a [(&'a str, usize)]);

/// `files` checked with the environment.
fn checked(files: &[Module]) -> Checked {
    let program = files.iter().map(|(name, text, imports)| Linked {
        file: File { name, text },
        module: parse_file(text.as_bytes(), FileKind::Ts).program,
        imports: imports.iter().map(|(specifier, to)| ((*specifier).to_owned(), *to)).collect::<HashMap<_, _>>(),
    });
    check_linked(program.collect(), ENVIRONMENT)
}

/// The messages of the diagnostics, with the file and the first byte of each.
fn found(checked: &Checked) -> Vec<(usize, u32, &str)> {
    checked.diagnostics.iter().map(|d| (d.file, d.start, d.message.as_str())).collect()
}

#[test]
fn every_module_sees_them() {
    let main = "import { b } from \"./b\";\nexport const c: Context<{ id: size }> = b({ params: { id: 1 } });\n\
        export const m: \"a\" | \"b\" = settings.mode;\nexport const n: size = twice(() => 1);\nexport const i: Item<size[]> = 2;\n";
    let other = "export function b(context: Context<{ id: size }>): Context<{ id: size }> {\n  return context;\n}\n";
    let checked = checked(&[("main.ts", main, &[("./b", 1)]), ("b.ts", other, &[])]);
    assert_eq!(found(&checked), []);
}

#[test]
fn their_types_are_checked() {
    let text = "export const a: size = \"x\";\nexport const b = settings.other;\nexport const c: Item<string[]> = 1;\n";
    let checked = checked(&[("main.ts", text, &[])]);
    let at = |part: &str| u32::try_from(text.find(part).expect("a part")).expect("an offset");
    assert_eq!(
        found(&checked),
        [
            (0, at("a:"), "Type 'string' is not assignable to type 'number'."),
            (0, at("other"), "Property 'other' does not exist on type 'Settings'."),
            (0, at("c:"), "Type 'number' is not assignable to type 'string'."),
        ]
    );
}

#[test]
fn a_module_that_declares_a_name_has_its_own() {
    let own = "type size = string;\ninterface Context { id: size }\nconst settings = 1;\n\
        export const a: Context = { id: \"x\" };\nexport const b: number = settings;\n";
    let other = "export const a: size = 1;\nexport const m = settings.mode;\n";
    let checked = checked(&[("own.ts", own, &[]), ("other.ts", other, &[])]);
    assert_eq!(found(&checked), []);
}

#[test]
fn a_misspelt_name_is_told_the_right_one() {
    let checked = checked(&[("main.ts", "export const a = setings.mode;\n", &[])]);
    assert_eq!(found(&checked), [(0, 17, "Cannot find name 'setings'. Did you mean 'settings'?")]);
}

#[test]
fn a_program_without_an_environment_does_not_have_them() {
    let checked = check(&[File { name: "main.ts", text: "export const a: size = 1;\n" }]);
    assert_eq!(found(&checked), [(0, 16, "Cannot find name 'size'.")]);
}

#[test]
fn the_environment_is_no_module_of_the_program() {
    let checked = checked(&[("main.ts", "export const a: size = 1;\n", &[])]);
    assert_eq!(checked.program.modules.len(), 1);
}

#[test]
fn a_primitive_type_keeps_its_name() {
    let text = "const value: unknown = 1;\nexport const n = value as number;\n";
    let labels = |checked: Checked| checked.diagnostics.into_iter().map(|d| d.label).collect::<Vec<_>>();
    assert_eq!(labels(checked(&[("main.ts", text, &[])])), ["cast from 'unknown' to 'number'"]);
}
