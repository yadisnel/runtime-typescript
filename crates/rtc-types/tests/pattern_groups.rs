//! The named groups of the patterns of `re` (025 FR-003): each is a property of the type argument that the tag gets,
//! and a pattern that is no pattern is an error of the program.

use std::collections::HashMap;

use rtc_syntax::parse::{FileKind, parse_file};
use rtc_types::{Checked, File, Linked, check_linked};

const TEXT: &str = "export declare class Regex<Groups> {\n  private constructor();\n  \
    captures(s: string): Groups | null;\n}\n\
    export declare function re<Groups>(strings: TemplateStringsArray, ...subs: never[]): Regex<Groups>;\n";

/// `main` checked with a module `re.ts` that has the tag, whose name is `name`.
fn checked_from(name: &str, main: &str) -> Checked {
    let linked = |name, text: &'static str, imports| Linked {
        file: File { name, text },
        module: parse_file(text.as_bytes(), FileKind::Ts).program,
        imports,
    };
    let text: &'static str = Box::leak(format!("import {{ re, Regex }} from \"rt:text\";\n{main}").into_boxed_str());
    let name: &'static str = Box::leak(name.to_owned().into_boxed_str());
    let imports = HashMap::from([("rt:text".to_owned(), 1)]);
    check_linked(vec![linked("main.ts", text, imports), linked(name, TEXT, HashMap::new())], "")
}

/// The messages of the errors of `main`, each with the text it is at.
fn errors_from(name: &str, main: &str) -> Vec<(String, String)> {
    let text = format!("import {{ re, Regex }} from \"rt:text\";\n{main}");
    let found = checked_from(name, main).diagnostics;
    found.iter().map(|d| (text[d.start as usize..d.end as usize].to_owned(), d.message.clone())).collect()
}

fn errors(main: &str) -> Vec<(String, String)> {
    errors_from("rt:text/regex.ts", main)
}

/// The type of the groups of `pattern`, as a message writes it.
fn groups(pattern: &str) -> String {
    let found = errors(&format!("export const wrong: Regex<number> = re`{pattern}`;\n"));
    let message = &found.first().unwrap_or_else(|| panic!("no error for {pattern}")).1;
    let rest = message.strip_prefix("Type 'Regex<").unwrap_or_else(|| panic!("{message}"));
    rest.split_once(">' is not assignable").unwrap_or_else(|| panic!("{message}")).0.to_owned()
}

#[test]
fn a_pattern_without_names_has_no_groups() {
    for pattern in ["", r"\d+", r"(\d+)-(a|b)", r"(?:a)(?=b)(?<=c)(?<!d)", r"[(?<a>)]", r"\(?<a>"] {
        assert_eq!(groups(pattern), "{}", "{pattern}");
    }
}

#[test]
fn a_group_that_always_takes_part_is_a_string() {
    let both = "{ year: string; month: string; }";
    assert_eq!(groups(r"(?<year>\d{4})-(?<month>\d{2})"), both);
    assert_eq!(groups(r"(?<year>\d(?<month>x))/gi"), both);
    for pattern in [
        "(?<a>x)+",
        "(?<a>x)+?",
        "(?<a>x){1,}",
        "(?<a>x){2}",
        "(?:(?<a>x))",
        "(?=(?<a>x))",
        "(?<a>x|y)",
        "(?i:(?<a>x))",
    ] {
        assert_eq!(groups(pattern), "{ a: string; }", "{pattern}");
    }
}

#[test]
fn a_group_that_may_take_no_part_may_be_undefined() {
    for pattern in [
        "(?<a>x)?",
        "(?<a>x)*",
        "(?<a>x)??",
        "(?<a>x){0}",
        "(?<a>x){0,3}",
        "(?<a>x)|y",
        "z(?:y|(?<a>x))",
        "(?:b(?<a>x))?",
        "(?:(?:(?<a>x))*b)+",
        "(?!(?<a>x))",
        "(?<!(?<a>x))",
    ] {
        assert_eq!(groups(pattern), "{ a: string | undefined; }", "{pattern}");
    }
    // A quantifier is of the part before it only.
    for pattern in ["(?<a>x)b?(?<c>y)*", "(?<a>x)[b]*(?<c>y)?", r"(?<a>x)\d{0,2}(?<c>y)??", "(?<a>x)(b)?(?:(?<c>y))*"] {
        assert_eq!(groups(pattern), "{ a: string; c: string | undefined; }", "{pattern}");
    }
    // This brace is a character.
    assert_eq!(groups("(?<a>x){0"), "{ a: string; }");
}

#[test]
fn a_name_in_several_alternatives_is_one_group() {
    assert_eq!(groups("(?<a>x)|(?<a>y)"), "{ a: string; }");
    assert_eq!(groups("(?:(?<a>x)|(?<a>y))-(?<b>z)"), "{ a: string; b: string; }");
    assert_eq!(groups("(?<a>x)|(?<a>y)|z"), "{ a: string | undefined; }");
    assert_eq!(groups("(?<a>x)(?<b>w)|(?<a>y)"), "{ a: string; b: string | undefined; }");
}

#[test]
fn the_groups_are_read_with_their_types() {
    let main = "const date = re`(?<year>\\d{4})-(?<month>\\d{2})?`;\nconst found = date.captures(\"2026-12\");\n\
        export const year: string = found === null ? \"\" : found.year;\n\
        export const month: string = found === null ? \"\" : found.month;\n\
        export const day = found === null ? \"\" : found.day;\n";
    let found = errors(main);
    let messages: Vec<&str> = found.iter().map(|(_, message)| message.as_str()).collect();
    assert_eq!(
        messages,
        [
            "Type 'string | undefined' is not assignable to type 'string'.",
            "Property 'day' does not exist on type '{ year: string; month: string | undefined; }'."
        ]
    );
}

#[test]
fn a_type_argument_has_to_take_the_groups() {
    assert_eq!(errors("export const a = re<{ a?: string }>`(?<a>x)(?<b>y)`;\n"), []);
    let wrong = errors("export const a = re<{ b: string }>`(?<a>x)`;\n");
    let message = "Type '{ a: string; }' is not assignable to type '{ b: string; }'.";
    assert_eq!(wrong, [("{ b: string }".to_owned(), message.to_owned())]);
    let wrong = errors("export const a = re<{ a: number }>`(?<a>x)`;\n");
    let message = "Type '{ a: string; }' does not satisfy the constraint '{ a: number; }'.";
    assert!(wrong.len() == 1 && wrong[0].1.starts_with(message), "{wrong:?}");
}

#[test]
fn a_wrong_pattern_is_an_error_at_its_place() {
    let place = |pattern: &str| {
        let found = errors(&format!("export const a = re`{pattern}`;\n"));
        assert_eq!(found.len(), 1, "{pattern}: {found:?}");
        found.into_iter().next().expect("an error")
    };
    assert_eq!(place("ab(?<a>x)(?<a>y)").0, "a");
    assert_eq!(place("a**").1, "There is nothing available for repetition.");
    assert_eq!(place("(a").1, "')' expected.");
    assert_eq!(place("é(?<n>x)\\k<m>").0, "m");
    assert_eq!(place("a/gg").1, "Duplicate regular expression flag.");
}

#[test]
fn a_slash_that_ends_no_pattern_is_a_character() {
    assert_eq!(groups("a/b(?<c>x)"), "{ c: string; }");
    assert_eq!(groups("(?<c>x)/b/i"), "{ c: string; }");
    assert_eq!(errors("export const a = re`a/b)`;\n")[0].0, ")");
}

#[test]
fn only_the_tag_of_the_library_reads_its_pattern() {
    assert_eq!(errors_from("own.ts", "export const a = re`(?<a>x`;\n"), []);
    let renamed = "const mine = re;\nexport const wrong: Regex<number> = mine`(?<a>x)`;\n";
    assert!(errors(renamed)[0].1.starts_with("Type 'Regex<{ a: string; }>'"), "{:?}", errors(renamed));
}
