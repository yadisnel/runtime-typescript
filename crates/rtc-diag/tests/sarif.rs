//! The SARIF 2.1.0 form (016 FR-003): the log GitHub code scanning reads.

use rtc_diag::sarif::render;
use rtc_diag::{Diagnostic, Report, Severity, Source, Span};

#[test]
fn a_log_has_the_rules_the_results_and_their_fixes() {
    let sources = [Source::project("src/a b.ts", "let é = 1;\n"), Source::project("src/b.ts", "x\n")];
    let found = vec![
        Diagnostic::error("type::a", "wrong")
            .at(Span { file: 0, start: 4, end: 6 }, "this")
            .label(Span { file: 1, start: 0, end: 1 }, "")
            .help("rename it")
            .note("a fact")
            .edit(Span { file: 0, start: 4, end: 6 }, "e"),
        Diagnostic::error("type::a", "again").at(Span { file: 1, start: 0, end: 1 }, ""),
        Diagnostic::error("lint::b", "old").severity(Severity::Warning).edit(Span { file: 1, start: 0, end: 0 }, "y"),
    ];
    let shown = render(&Report::new(found), &sources, "0.1.0", &|code| format!("about {code}"));
    let expected = concat!(
        r#"{"$schema":"https://json.schemastore.org/sarif-2.1.0.json","version":"2.1.0","runs":[{"tool":{"driver":{"#,
        r#""name":"rt","version":"0.1.0","rules":["#,
        r#"{"id":"lint::b","shortDescription":{"text":"about lint::b"}},"#,
        r#"{"id":"type::a","shortDescription":{"text":"about type::a"}}]}},"columnKind":"utf16CodeUnits","results":["#,
        r#"{"ruleId":"lint::b","ruleIndex":0,"level":"warning","message":{"text":"old"},"fixes":[{"#,
        r#""description":{"text":"rewrite it"},"artifactChanges":[{"artifactLocation":{"uri":"src/b.ts"},"#,
        r#""replacements":[{"deletedRegion":{"startLine":1,"startColumn":1,"endLine":1,"endColumn":1},"#,
        r#""insertedContent":{"text":"y"}}]}]}]},"#,
        r#"{"ruleId":"type::a","ruleIndex":1,"level":"error","message":{"text":"wrong\nrename it\na fact"},"#,
        r#""locations":[{"physicalLocation":{"artifactLocation":{"uri":"src/a%20b.ts"},"#,
        r#""region":{"startLine":1,"startColumn":5,"endLine":1,"endColumn":6}},"message":{"text":"this"}}],"#,
        r#""relatedLocations":[{"physicalLocation":{"artifactLocation":{"uri":"src/b.ts"},"#,
        r#""region":{"startLine":1,"startColumn":1,"endLine":1,"endColumn":2}}}],"#,
        r#""fixes":[{"description":{"text":"rename it"},"artifactChanges":[{"artifactLocation":{"uri":"src/a%20b.ts"},"#,
        r#""replacements":[{"deletedRegion":{"startLine":1,"startColumn":5,"endLine":1,"endColumn":6},"#,
        r#""insertedContent":{"text":"e"}}]}]}]},"#,
        r#"{"ruleId":"type::a","ruleIndex":1,"level":"error","message":{"text":"again"},"locations":["#,
        r#"{"physicalLocation":{"artifactLocation":{"uri":"src/b.ts"},"#,
        r#""region":{"startLine":1,"startColumn":1,"endLine":1,"endColumn":2}}}]}]}]}"#,
        "\n"
    );
    assert_eq!(shown, expected);
}
