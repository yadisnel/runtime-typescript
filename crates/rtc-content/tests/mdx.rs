//! The texts of MDX. What each one means was compared with `@mdx-js/mdx` 3.1.1 and `remark-gfm` 4.

use rtc_content::mdx::{Components, Mdx, Problem, markdown, module};
use rtc_content::{Options, Tags, parse};
use rtc_syntax::parse::{FileKind, parse_file};

fn made(text: &str) -> Mdx {
    let made = module(text, Options::mdx(), None).unwrap_or_else(|problem| unreachable!("{text}: {problem:?}"));
    let parsed = parse_file(made.code.as_bytes(), FileKind::Tsx);
    assert_eq!(parsed.diagnostics, [], "{}", made.code);
    made
}

/// What the component of `text` returns, without the ends of the lines between two elements.
fn body(text: &str) -> String {
    let code = made(text).code;
    let (_, rest) = code.split_once("return <>").expect("the start of the content");
    rest.strip_suffix("</>;\n}\n").expect("its end").replace('\n', "")
}

fn wrong(text: &str) -> Problem {
    module(text, Options::mdx(), None).expect_err(text)
}

#[test]
fn the_elements_and_the_expressions_are_code() {
    assert_eq!(body("# Hi {name}!"), "<h1 id=\"hi-\">{\"Hi \"}{name}{\"!\"}</h1>");
    assert_eq!(body("a <Mark at={1}>*b*</Mark>"), "<p>{\"a \"}<Mark at={1}><em>{\"b\"}</em></Mark></p>");
    assert_eq!(body("| a |\n|---|\n| {b} |").matches("<td>{b}</td>").count(), 1);
    assert_eq!(body("- <b>\n    x\n  </b>"), "<ul><li><b>{\"x\"}</b></li></ul>");
}

#[test]
fn a_paragraph_of_code_alone_is_no_paragraph() {
    assert_eq!(body("<b>hi *x*</b>"), "<b>{\"hi \"}<em>{\"x\"}</em></b>");
    assert_eq!(body("{1} {2}"), "{1}{2}");
    assert_eq!(body("<b> </b>"), "<b></b>");
    assert_eq!(body("a <b> </b>"), "<p>{\"a \"}<b>{\" \"}</b></p>");
    assert_eq!(body("{1} x"), "<p>{1}{\" x\"}</p>");
    assert_eq!(body("<div>\n\n# a\n\n</div>"), "<div><h1 id=\"a\">{\"a\"}</h1></div>");
    assert_eq!(body("<div>\n  *hi*\n</div>"), "<div><p><em>{\"hi\"}</em></p></div>");
}

#[test]
fn code_ends_a_paragraph_only_when_its_lines_have_nothing_else() {
    assert_eq!(body("a\n<b/>"), "<p>{\"a\"}</p><b/>");
    assert_eq!(body("a\n{1} b"), "<p>{\"a\"}{\"\\n\"}{1}{\" b\"}</p>");
    assert_eq!(body("a\n<b\nc>d</b> e"), "<p>{\"a\"}{\"\\n\"}<b\nc>{\"d\"}</b>{\" e\"}</p>".replace('\n', ""));
    assert_eq!(body("<a\n\nb/>"), "<a b/>".replace(' ', ""));
}

#[test]
fn a_sign_may_be_text() {
    assert_eq!(body("a < b \\{c\\} \\<d &lt;"), "<p>{\"a < b {c} <d <\"}</p>");
    assert_eq!(body("`{a}` `<b>`"), "<p><code>{\"{a}\"}</code>{\" \"}<code>{\"<b>\"}</code></p>");
    assert_eq!(
        body("```ts\nconst a = {};\n```"),
        "<pre><code class=\"language-ts\">{\"const a = {};\\n\"}</code></pre>"
    );
}

#[test]
fn indentation_is_not_code() {
    assert_eq!(body("    a\n\n\tb"), "<p>{\"a\"}</p><p>{\"b\"}</p>");
}

#[test]
fn the_imports_and_the_exports_go_first() {
    let text = "import A from \"./a.tsx\";\n\nText\n\nexport const b = {\n  c: 1,\n\n  d: 2,\n};\n\n<A b={b.c} />\n";
    let made = made(text);
    let start = concat!(
        "import A from \"./a.tsx\";\nexport const b = {\n  c: 1,\n\n  d: 2,\n};\n",
        "import type { JSX as MdxJsx } from \"rt:ui\";\nexport default function MdxContent()",
    );
    assert!(made.code.starts_with(start), "{}", made.code);
    let line = made.code.lines().position(|line| line.starts_with("<A b")).expect("the element") + 1;
    assert_eq!((made.source_line(1), made.source_line(4), made.source_line(line)), (1, 7, 11));
    // The end of the component is of the last line.
    let last = made.code.lines().count();
    assert_eq!((made.source_line(last - 1), made.source_line(last)), (11, 11));
    // They are text where a paragraph has begun, and with spaces before them.
    assert_eq!(body("text\nexport const a = 1"), "<p>{\"text\"}{\"\\n\"}{\"export const a = 1\"}</p>");
    assert_eq!(body("  import a from 'a'"), "<p>{\"import a from 'a'\"}</p>");
    // A heading and a rule are whole, so what comes after them may be code.
    assert_eq!(body("# a\nexport const b = 1"), "<h1 id=\"a\">{\"a\"}</h1>");
    assert_eq!(body("***\nimport b from 'b'"), "<hr />");
}

#[test]
fn the_default_export_has_the_content_inside() {
    let code =
        made("export default function Page({ children }: Props): JSX.Element {\n  return <a>{children}</a>;\n}\n\nhi")
            .code;
    assert!(code.starts_with("const MdxLayout = function Page("), "{code}");
    assert!(code.contains("return <MdxLayout>") && code.contains("</MdxLayout>;"), "{code}");
    let code = made("import Page from \"./page.tsx\";\nexport default Page;\n\nhi").code;
    assert!(code.contains("const MdxLayout = Page;"), "{code}");
    assert!(wrong("export { default } from \"./page.tsx\";").message.contains("export default"));
    assert!(wrong("export default a;\n\nb\n\nexport default c;").message.contains("two default exports"));
}

#[test]
fn a_folder_writes_its_elements_with_its_components() {
    let names = ["h1".to_owned(), "a".to_owned(), "code".to_owned()];
    let components = Components { module: "../mdx.tsx", names: &names };
    let code = module("# a\n[b](c) `d` <a/>", Options::mdx(), Some(components)).expect("a module").code;
    assert!(code.contains("import { components as mdxGiven } from \"../mdx.tsx\";"), "{code}");
    assert!(
        code.contains("const mdxComponents = { h1: mdxComponent(mdxGiven.h1), a: mdxComponent(mdxGiven.a), "),
        "{code}"
    );
    assert!(code.contains("<mdxComponents.h1 id=\"a\">{\"a\"}</mdxComponents.h1>"), "{code}");
    assert!(code.contains("<p><mdxComponents.a href=\"c\">{\"b\"}</mdxComponents.a>"), "{code}");
    // What the text writes as an element is that element.
    assert!(code.contains("<mdxComponents.code>{\"d\"}</mdxComponents.code>{\" \"}<a/>"), "{code}");
}

#[test]
fn a_text_of_markdown_has_the_components_of_its_folder() {
    let names = ["em".to_owned()];
    let components = Components { module: "./mdx-components.tsx", names: &names };
    let made = |text: &str, tags| {
        let made = markdown(text, Options { tags, ..Options::default() }, Some(components));
        assert_eq!(parse_file(made.code.as_bytes(), FileKind::Tsx).diagnostics, [], "{}", made.code);
        made.code
    };
    let shown = made("*a* {b} <i>c</i>", Tags::Shown);
    assert!(shown.contains("<mdxComponents.em>{\"a\"}</mdxComponents.em>{\" {b} \"}{\"<i>\"}"), "{shown}");
    let tags = made("*a* <i>c</i>\n\n<div>\n", Tags::Html);
    assert!(tags.contains("{mdxTags(\"<i>\")}{\"c\"}{mdxTags(\"</i>\")}"), "{tags}");
    assert!(tags.contains("import { unsafeHTML as mdxTags } from \"rt:ui\";"), "{tags}");
    // A block of tags that are shown is a paragraph, as it is without components.
    let shown = made("<div>\na\n</div>\n", Tags::Shown);
    assert!(shown.contains(r#"<p>{"<div>\na\n</div>"}</p>"#), "{shown}");
}

#[test]
fn the_content_takes_props_when_it_says_them() {
    assert!(made("{props.a}").code.contains("MdxContent(props: object)"));
    assert!(made("{a}").code.contains("MdxContent()"));
}

#[test]
fn the_attributes_of_markdown_are_those_of_jsx() {
    let table = body("| a |\n|:-:|\n| b |");
    assert!(table.contains("<th style=\"text-align: center\">"), "{table}");
    assert!(body("- [x] a").contains("<input type=\"checkbox\" checked disabled />"));
    assert!(body("[a](javascript:b)").contains("href=\"\""));
    assert!(body("a[^1]\n\n[^1]: b <c/>").contains("<c/>"));
}

#[test]
fn a_mistake_has_its_line() {
    for (text, line, said) in [
        ("a\n\nb {", 3, "ends without }"),
        ("a\nb <!-- c -->", 2, "{/* text */}"),
        ("> <https://a.b>", 1, "[text](address)"),
        ("a\n\n</b>", 3, "closes no element"),
        ("<a>*b</a>*", 1, "closes no element"),
        ("<a>\n<b>\n</a>", 3, "instead of `</b>`"),
        ("* a\n\n  <b>\n  c", 3, "no `</b>`"),
        ("[a]: /b\nc {", 2, "ends without }"),
        ("| a |\n|---|\n| b |\n| {c |", 4, "ends without }"),
        ("a\n\nimport is good", 3, "not whole"),
        ("export const a = 1\n# x", 1, "not whole"),
        ("> {1 +\n2}", 1, "ends without }"),
    ] {
        let problem = wrong(text);
        assert!(problem.line == line && problem.message.contains(said), "{text}: {problem:?}");
    }
}

#[test]
fn only_a_text_of_mdx_has_code() {
    let events = parse("import a from 'b'\n\n{c} <d>\n\n    e", Options::default());
    assert!(!format!("{events:?}").contains("Expression") && format!("{events:?}").contains("Code"), "{events:?}");
}
