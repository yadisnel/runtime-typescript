//! The names that the statements of a module give to what it exports.

use rt_doc::declared::{Declared, module};
use rtc_syntax::parse::{FileKind, parse_file};

fn exported(text: &str) -> Vec<Declared> {
    module(text, &parse_file(text.as_bytes(), FileKind::Ts).program.expect("a module"))
}

fn signatures(text: &str) -> Vec<(String, String)> {
    exported(text).into_iter().map(|one| (one.name, one.signature)).collect()
}

fn named(names: &[(&str, &str)]) -> Vec<(String, String)> {
    names.iter().map(|(name, signature)| ((*name).to_owned(), (*signature).to_owned())).collect()
}

#[test]
fn what_a_module_gives_by_default_has_an_entry() {
    let of_function = "/** The rules. */\nexport default function robots(): string {\n  return \"\";\n}\n";
    assert_eq!(signatures(of_function), named(&[("default", "function robots(): string")]));
    assert_eq!(exported(of_function)[0].doc, "The rules.");
    let of_class = "export default class {\n  size: number = 1;\n}\n";
    assert_eq!(signatures(of_class), named(&[("default", "class {\n  size: number;\n}")]));
    assert_eq!(exported(of_class)[0].members.len(), 1);
    let of_interface = "export default interface Size {\n  width: number;\n}\n";
    assert_eq!(signatures(of_interface), named(&[("default", "interface Size {\n  width: number;\n}")]));
    let of_arrow = "export default (a: number): number => a;\n";
    assert_eq!(signatures(of_arrow), named(&[("default", "const default = (a: number): number")]));
    let of_object = exported("export default {\n  /** Where it listens. */\n  port: 80,\n};\n");
    assert_eq!((of_object[0].name.as_str(), of_object[0].signature.as_str()), ("default", "const default"));
    assert_eq!(of_object[0].members[0].doc, "Where it listens.");
}

#[test]
fn what_is_declared_before_has_every_name_that_it_is_given() {
    let text = "function half(): void {}\nexport { half as a, half as b };\nexport default half;\n";
    let half = "function half(): void";
    assert_eq!(signatures(text), named(&[("a", half), ("b", half), ("default", half)]));
    let text = "export function half(): void {}\nexport default half;\n";
    assert_eq!(signatures(text), named(&[("half", half), ("default", half)]));
}

#[test]
fn each_name_of_a_pattern_has_an_entry() {
    let text = "export const { width, size: [height = 1, ...others] } = shape;\n";
    let wanted = [("width", "const width"), ("height", "const height"), ("others", "const others")];
    assert_eq!(signatures(text), named(&wanted));
}
