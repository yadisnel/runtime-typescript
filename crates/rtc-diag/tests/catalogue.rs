//! The catalogue of codes (016 FR-004 to FR-006).

use rtc_diag::explain::{explain, list, similar};
use rtc_diag::{Code, Severity};

#[test]
fn every_code_is_found_by_its_name_in_order() {
    let names: Vec<&str> = Code::all().map(Code::name).collect();
    assert!(names.is_sorted(), "{names:?}");
    for code in Code::all() {
        assert_eq!(Code::from_name(code.name()), Some(code));
        assert!(code.summary().ends_with('.'), "{}", code.name());
        assert!(code.help().ends_with('.'), "{}", code.name());
    }
    assert_eq!(Code::from_name("strict::nothing"), None);
}

#[test]
fn a_code_makes_a_diagnostic_with_its_severity_and_its_help() {
    let diagnostic = Code::StrictVar.diagnostic("a 'var'");
    assert_eq!((diagnostic.code, diagnostic.severity), ("strict::var", Severity::Error));
    assert_eq!(diagnostic.help.as_deref(), Some(Code::StrictVar.help()));
    assert_eq!(diagnostic.message, "a 'var'");
}

#[test]
fn the_explanation_has_the_page_and_the_list_every_code() {
    let text = explain(Code::StrictVar);
    assert!(text.starts_with("strict::var: A variable is declared with `var`.\n\nA `var` belongs to"), "{text}");
    assert!(text.contains("```ts wrong\nvar count = 0;\n"), "{text}");
    assert!(text.ends_with("\n\nWhat to do: Use `let`, or `const` when it is not assigned again.\n"), "{text}");
    let list = list();
    assert_eq!(list.lines().count(), Code::all().count());
    let row = list.lines().find(|line| line.starts_with("strict::var ")).expect("its row");
    assert!(row.ends_with("  A variable is declared with `var`."), "{row}");
}

#[test]
fn a_misspelled_code_suggests_the_nearest() {
    let similar = |name: &str| similar(name, Code::all().map(Code::name));
    assert_eq!(similar("strict::vars"), ["strict::var"]);
    assert_eq!(similar("type::not-asignable").first(), Some(&"type::not-assignable"));
    assert!(similar("strict::a").len() <= 3);
    assert_eq!(similar("nothing"), Vec::<&str>::new());
}

#[test]
fn the_examples_of_a_page_are_its_marked_blocks_with_their_files() {
    use rtc_diag::examples::{Example, examples};
    let file = |path: &str, text: &str| (path.to_owned(), text.to_owned());
    let text = "Text.\n\n```ts wrong\na;\n// src/b.ts\nb;\n```\n\n```text\nno example\n```\n\n```tsx right\n// src/c.tsx\n\
                c;\n// a comment\n// src/ has it\n// native/d.d.ts\nd;\n```\n";
    let expected = [
        Example { wrong: true, files: vec![file("src/main.ts", "a;\n"), file("src/b.ts", "b;\n")] },
        Example {
            wrong: false,
            files: vec![file("src/c.tsx", "c;\n// a comment\n// src/ has it\n"), file("native/d.d.ts", "d;\n")],
        },
    ];
    assert_eq!(examples(text), expected);
}
