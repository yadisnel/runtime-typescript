//! The examples of the specification of `CommonMark` 0.31.2 and of the extensions of GitHub (069 SC-001).

use rt_json_core::Value;
use rtc_content::{Options, Tags, parse, to_html};

/// The number, the section, the text and the HTML of each example.
fn examples(lines: &str) -> Vec<(i64, String, String, String)> {
    let one = |line: &str| {
        let example = rt_json_core::parse(line.as_bytes()).expect("an example");
        let text = |name: &str| example.get(name).and_then(Value::as_str).expect("a text").to_owned();
        let number = example.get("example").and_then(Value::as_i64).expect("a number");
        (number, text("section"), text("markdown"), text("html"))
    };
    lines.lines().map(one).collect()
}

/// The HTML of the examples that only have to end, as their file says it.
const ANY: &str = "<IGNORE>";

/// The examples whose HTML is another one, as a text.
fn wrong(lines: &str, options: Options) -> Vec<String> {
    let differs = |(number, section, markdown, html): (i64, String, String, String)| {
        let given = to_html(&parse(&markdown, options), options);
        (given != html && html.trim_end() != ANY)
            .then(|| format!("{number} {section}\n{markdown}--- expected\n{html}--- given\n{given}"))
    };
    examples(lines).into_iter().filter_map(differs).collect()
}

#[test]
fn every_example_of_commonmark_has_its_html() {
    let options = Options { tags: Tags::Html, github: false, heading_ids: false, colours: false };
    let lines = include_str!("data/commonmark-0.31.2.jsonl");
    let wrong = wrong(lines, options);
    assert_eq!(examples(lines).len(), 652);
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn every_example_of_the_extensions_of_github_has_its_html() {
    let options = Options { tags: Tags::Html, github: true, heading_ids: false, colours: false };
    let wrong = wrong(include_str!("data/gfm-0.29.0.13.jsonl"), options);
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}
