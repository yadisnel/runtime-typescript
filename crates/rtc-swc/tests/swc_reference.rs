//! The copy of SWC against the original (006 research R4): every fixture of `tests/fixtures` (SWC's own parser
//! fixtures: TypeScript, the TypeScript compiler's cases, JSX, JavaScript, errors and recovery) parses here to the same
//! `Debug` text as in SWC at `da79677`, whose SHA-256 and length `tests/data/record.sh` recorded in
//! `tests/data/reference.tsv`. The text holds the result, the recovered errors and the comments by position, and the
//! syntax is chosen with the rule of `tests/data/rt_record.rs`.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use rtc_swc::ast::EsVersion;
use rtc_swc::common::BytePos;
use rtc_swc::common::comments::SingleThreadedComments;
use rtc_swc::parser::lexer::Lexer;
use rtc_swc::parser::{EsSyntax, Parser, StringInput, Syntax, TsSyntax};

fn syntax_of(path: &str) -> Syntax {
    let ext = path.rsplit('.').next().unwrap_or_default();
    match ext {
        "ts" | "mts" | "cts" => Syntax::Typescript(TsSyntax {
            decorators: true,
            dts: path.ends_with(".d.ts") || path.ends_with(".d.mts") || path.ends_with(".d.cts"),
            ..Default::default()
        }),
        "tsx" => Syntax::Typescript(TsSyntax {
            tsx: true,
            decorators: true,
            ..Default::default()
        }),
        _ => Syntax::Es(EsSyntax {
            jsx: ext == "jsx" || path.starts_with("jsx/"),
            decorators: true,
            auto_accessors: true,
            explicit_resource_management: true,
            import_attributes: true,
            ..Default::default()
        }),
    }
}

/// The text `rt_record.rs` writes for one fixture, built with the copy.
fn record(src: &str, path: &str) -> String {
    let comments = SingleThreadedComments::default();
    let end = BytePos(1 + u32::try_from(src.len()).expect("a fixture under 4 GiB"));
    let lexer = Lexer::new(
        syntax_of(path),
        EsVersion::latest(),
        StringInput::new(src, BytePos(1), end),
        Some(&comments),
    );
    let mut parser = Parser::new_from(lexer);
    let result = parser.parse_program();
    let errors = parser.take_errors();
    drop(parser);
    let (leading, trailing) = comments.take_all();
    let leading: BTreeMap<_, _> = leading.take().into_iter().collect();
    let trailing: BTreeMap<_, _> = trailing.take().into_iter().collect();
    format!("{result:#?}\nerrors: {errors:#?}\nleading: {leading:#?}\ntrailing: {trailing:#?}\n")
}

/// The stack of each parse: deep enough for the deepest fixture in a build without optimization.
const STACK: usize = 256 << 20;

#[test]
fn every_fixture_parses_as_in_the_original() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let reference =
        fs::read_to_string(root.join("tests/data/reference.tsv")).expect("the recorded outputs");
    let differ_dir = root.join("../../target/swc-copy");
    let mut differ = Vec::new();
    let mut cases = 0;
    for line in reference.lines() {
        let [path, sha, len] = line.split('\t').collect::<Vec<_>>()[..] else {
            panic!("a malformed line: {line}")
        };
        let src = String::from_utf8_lossy(
            &fs::read(root.join("tests/fixtures").join(path)).expect("a fixture"),
        )
        .into_owned();
        // The original grows its stack with `stacker`; the copy parses on a thread with a large one (R4).
        let owned_path = path.to_owned();
        let text = std::thread::Builder::new()
            .stack_size(STACK)
            .spawn(move || record(&src, &owned_path))
            .expect("a parser thread")
            .join()
            .expect("the parse");
        if xtask::sha256::hex(text.as_bytes()) != sha || text.len().to_string() != len {
            let out = differ_dir.join(format!("{path}.debug"));
            fs::create_dir_all(out.parent().expect("a parent")).expect("the output folder");
            fs::write(&out, &text).expect("the output");
            differ.push(path.to_owned());
        }
        cases += 1;
    }
    assert!(cases > 5900, "{cases} fixtures");
    assert!(
        differ.is_empty(),
        "{} of {cases} fixtures differ from the original (the copy's text is under target/swc-copy):\n{}",
        differ.len(),
        differ
            .iter()
            .take(30)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}
