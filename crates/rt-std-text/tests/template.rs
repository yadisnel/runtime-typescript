//! The templates of `Template` as the compiler reads them (025 FR-006).

use rt_std_text::template::{Kind, Part, Variable, parts};

/// The variable `path`, which is in `source` after `before`.
fn variable(source: &str, before: &str, path: &str) -> Variable {
    let start = source.find(before).expect("a tag") + before.len();
    assert_eq!(&source[start..start + path.len()], path);
    Variable { names: path.split('.').map(str::to_owned).collect(), at: start..start + path.len() }
}

#[test]
fn a_template_has_its_variables_in_order() {
    assert_eq!(parts(""), Ok(Vec::new()));
    assert_eq!(parts("a } { }} b"), Ok(Vec::new()));
    let source = "{{a}} and {{\u{feff} b.c\n|upper| trim }}{{this}}";
    let value = |before, path| Part::Value(variable(source, before, path));
    let expected = vec![value("{{", "a"), value("\u{feff} ", "b.c"), value("}}{{", "this")];
    assert_eq!(parts(source), Ok(expected));
}

#[test]
fn a_block_has_its_parts_and_those_of_its_else() {
    let source = "{{#each rows}}{{ a }}{{#if b.c}}{{d}}{{else}}{{e}}{{/if}}{{else}}{{f}}{{/ each }}{{g}}";
    let variable = |before, path| variable(source, before, path);
    let value = |before, path| Part::Value(variable(before, path));
    let inside = Part::Block {
        kind: Kind::If,
        variable: variable("#if ", "b.c"),
        parts: vec![value("b.c}}{{", "d")],
        otherwise: vec![value("{{else}}{{", "e")],
    };
    let rows = Part::Block {
        kind: Kind::Each,
        variable: variable("#each ", "rows"),
        parts: vec![value("{{ ", "a"), inside],
        otherwise: vec![value("{{/if}}{{else}}{{", "f")],
    };
    assert_eq!(parts(source), Ok(vec![rows, value("each }}{{", "g")]));
}

#[test]
fn a_wrong_template_says_what_is_wrong() {
    let cases = [
        ("\u{1f600}{{ a", "the tag at 2 has no end", "{{ a"),
        ("{{#if a}}", "the block 'if' has no end", "#if a"),
        ("{{#if a}}{{#each b}}{{/if}}{{/each}}", "'if' ends a block that is not open", "/if"),
        ("{{/if}}", "'if' ends a block that is not open", "/if"),
        ("{{else}}", "an 'else' without its block", "else"),
        ("{{#if a}}{{else}}{{else}}{{/if}}", "an 'else' without its block", "else"),
        ("{{#with a}}{{/with}}", "'with' is not a block of a template", "with"),
        ("{{# if a}}{{/if}}", "'' is not a block of a template", "{{# if a}}"),
        ("{{#if}}{{/if}}", "'' is not a variable of a template", "{{#if}}"),
        ("{{ a b }}", "'a b' is not a variable of a template", "a b"),
        ("{{ a..b }}", "'a..b' is not a variable of a template", "a..b"),
        ("x{{}}", "'' is not a variable of a template", "{{}}"),
        ("{{ a | loud }}", "'loud' is not a filter of a template", "loud"),
        ("{{ a | }}", "'' is not a filter of a template", "{{ a | }}"),
    ];
    for (source, message, place) in cases {
        let invalid = parts(source).expect_err(source);
        assert_eq!((invalid.message.as_str(), &source[invalid.at]), (message, place), "{source}");
    }
}
