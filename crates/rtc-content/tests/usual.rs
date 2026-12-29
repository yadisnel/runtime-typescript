//! What the usual options do, and the head of a file (069 FR-002, FR-003).

use rtc_content::frontmatter::{Problem, split};
use rtc_content::{Options, parse, slug, to_html};

fn html(text: &str) -> String {
    let options = Options::default();
    to_html(&parse(text, options), options)
}

#[test]
fn the_tags_of_a_text_are_shown() {
    assert_eq!(html("a <b>c</b>"), "<p>a &lt;b&gt;c&lt;/b&gt;</p>\n");
    assert!(!html("<script>\nalert(1)\n</script>\n").contains("<script"));
}

#[test]
fn a_link_never_runs_a_script() {
    for address in ["javascript:f()", "JaVaScRiPt:f()", "vbscript:f()", "data:text/html,a", "&#106;avascript:f()"] {
        let html = html(&format!("[a](<{address}>)"));
        assert!(!html.to_lowercase().contains("script:") && !html.contains("data:"), "{html}");
    }
    assert!(html("![a](data:image/png;base64,AA==)").contains("data:image/png"));
    assert!(html("[a](https://rt.dev/?a=1&b)").contains("href=\"https://rt.dev/?a=1&amp;b\""));
}

#[test]
fn each_heading_has_an_id_of_its_own() {
    assert_eq!(
        html("# One *two*\n# One two"),
        "<h1 id=\"one-two\">One <em>two</em></h1>\n<h1 id=\"one-two-1\">One two</h1>\n"
    );
    assert_eq!(slug("¿Qué hay, `rt`?"), "qué-hay-rt");
}

#[test]
fn a_file_has_its_head_and_its_text_apart() {
    let content = split("---\r\ntitle: One\r\ntags: [a, b]\r\n---\r\nText\r\n").expect("a head");
    let data = content.data.expect("the data");
    assert_eq!(data.get("title").and_then(|title| title.as_str()), Some("One"));
    assert_eq!((content.body, content.line), ("Text\r\n", 5));
    let content = split("Text\n---\n").expect("no head");
    assert_eq!((content.data, content.body, content.line), (None, "Text\n---\n", 1));
}

#[test]
fn a_wrong_head_says_its_line_in_the_file() {
    let open = Problem { message: "the head of the file has no line `---` at its end".to_owned(), line: 1, column: 1 };
    assert_eq!(split("---\ntitle: One\n"), Err(open));
    assert_eq!(split("---\ntitle: One\ntags: [a\n---\n").expect_err("a wrong head").line, 3);
}
