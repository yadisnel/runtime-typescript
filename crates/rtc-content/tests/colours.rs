//! The colours of the code (069 FR-004). The texts of `fixtures/highlight` are those of the tests of Visual Studio Code
//! 1.151.1, and each `.tokens` is what `vscode-textmate` 9.4.1 with `vscode-oniguruma` 2.0.1 gives for one with the same
//! grammars.

use std::fmt::Write as _;
use std::path::Path;

use rtc_content::highlight::{pieces, scopes};
use rtc_content::{Options, parse, to_html};

/// The parts of a text as the `.tokens` files have them: the line, its bytes and the scopes.
fn tokens(language: &str, text: &str) -> String {
    let mut out = String::new();
    for (range, names) in scopes(language, text).expect(language) {
        let start = text[..range.start].rfind('\n').map_or(0, |at| at + 1);
        // The reference has no end of a line in its parts.
        let end = range.end.min(text[start..].find('\n').map_or(text.len(), |at| start + at));
        if end > range.start {
            let line = text[..start].matches('\n').count() + 1;
            writeln!(out, "{line}:{}-{} {}", range.start - start, end - start, names.join(" ")).expect("a string");
        }
    }
    out
}

#[test]
fn the_parts_are_those_of_the_reference() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/highlight");
    let (mut count, mut wrong) = (0, String::new());
    for entry in std::fs::read_dir(&folder).expect("the texts") {
        let path = entry.expect("a text").path();
        let name = path.file_name().and_then(|name| name.to_str()).expect("a name");
        let Some((_, language)) = name.rsplit_once('.').filter(|(_, end)| *end != "tokens") else { continue };
        let text = std::fs::read_to_string(&path).expect("a text");
        let expected = std::fs::read_to_string(folder.join(format!("{name}.tokens"))).expect("its parts");
        let found = tokens(language, &text);
        count += 1;
        let first = expected.lines().zip(found.lines()).find(|(expected, found)| expected != found);
        if let Some((expected, found)) = first {
            writeln!(wrong, "{name}\n  - {expected}\n  + {found}").expect("a string");
        } else if expected.lines().count() != found.lines().count() {
            writeln!(wrong, "{name}: {} parts of {}", found.lines().count(), expected.lines().count())
                .expect("a string");
        }
    }
    assert!(count > 40, "{count} texts");
    assert!(wrong.is_empty(), "{wrong}");
}

#[test]
fn a_block_of_code_has_the_colours_of_its_language() {
    let options = Options { colours: true, ..Options::default() };
    let html = |text: &str| to_html(&parse(text, options), options);
    assert_eq!(
        html("```ts title\nconst a = \"<b>\";\n```"),
        "<pre><code class=\"language-ts\"><span class=\"hl-keyword\">const</span> <span class=\"hl-constant\">a</span> \
         <span class=\"hl-operator\">=</span> <span class=\"hl-string\">&quot;&lt;b&gt;&quot;</span>;\n</code></pre>\n"
    );
    assert_eq!(html("```\na\n```"), "<pre><code>a\n</code></pre>\n");
    assert_eq!(html("```klingon\na\n```"), "<pre><code class=\"language-klingon\">a\n</code></pre>\n");
}

#[test]
fn the_parts_of_a_text_have_all_of_it() {
    let text = "/* ñ */ let b = `a ${1}`\r\n// end";
    let found = pieces("TypeScript", text).expect("a language");
    assert_eq!(found.iter().map(|piece| &text[piece.range.clone()]).collect::<String>(), text);
    assert_eq!((found[0].class, &text[found[0].range.clone()]), ("hl-comment", "/* ñ */"));
}
