//! The copy of SWC against the original (006 research R4): every fixture of `tests/fixtures` (SWC's own parser
//! fixtures: TypeScript, the TypeScript compiler's cases, JSX, JavaScript, errors and recovery) and of `tests/found`
//! (inputs that reach code those fixtures do not: found by the `ts_parser` fuzz target, chosen from test262, TypeScript's
//! test cases and SWC's other test suites, or written by hand in `manual/`) parses here to the same
//! `Debug` text as in SWC at `da79677`, whose SHA-256 and length `tests/data/record.sh` recorded in
//! `tests/data/reference.tsv`, each fixture with two syntax configurations. The text holds the result, the recovered
//! errors and the comments by position, and the syntax is chosen with the rule of `tests/data/rt_record.rs`.
//! The fixtures that `tests/data/divergences.tsv` lists differ on purpose, where rt fixed a defect of SWC that changes
//! the text or where an input passes rt's nesting limit; for them the test checks the original's recorded text and the
//! copy's new one.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use rtc_swc::ast::{EsVersion, Program};
use rtc_swc::codegen::text_writer::JsWriter;
use rtc_swc::codegen::{Config, Emitter};
use rtc_swc::common::SourceMap;
use rtc_swc::common::comments::{Comments, SingleThreadedComments};
use rtc_swc::common::sync::Lrc;
use rtc_swc::parser::lexer::Lexer;
use rtc_swc::parser::{EsSyntax, Parser, StringInput, Syntax, TsSyntax};

/// The syntax of a fixture: `alt` is the second configuration, which flips JSX and the options the first leaves
/// off, to reach the parser's other paths.
fn syntax_of(path: &str, alt: bool) -> Syntax {
    let ext = path.rsplit('.').next().unwrap_or_default();
    let dts = path.ends_with(".d.ts") || path.ends_with(".d.mts") || path.ends_with(".d.cts");
    let jsx = ext == "jsx" || path.split('/').any(|folder| folder == "jsx");
    match (ext, alt) {
        ("ts" | "mts" | "cts", false) => Syntax::Typescript(TsSyntax {
            decorators: true,
            dts,
            ..Default::default()
        }),
        ("tsx", false) => Syntax::Typescript(TsSyntax {
            tsx: true,
            decorators: true,
            ..Default::default()
        }),
        ("ts" | "mts" | "cts" | "tsx", true) => Syntax::Typescript(TsSyntax {
            tsx: ext != "tsx",
            dts: !dts,
            no_early_errors: true,
            disallow_ambiguous_jsx_like: true,
            ..Default::default()
        }),
        (_, false) => Syntax::Es(EsSyntax {
            jsx,
            decorators: true,
            auto_accessors: true,
            explicit_resource_management: true,
            import_attributes: true,
            ..Default::default()
        }),
        (_, true) => Syntax::Es(EsSyntax {
            jsx: !jsx,
            fn_bind: true,
            decorators: true,
            decorators_before_export: true,
            export_default_from: true,
            allow_super_outside_method: true,
            allow_return_outside_function: true,
            ..Default::default()
        }),
    }
}

fn record(src: &str, path: &str, alt: bool) -> String {
    let cm = Lrc::new(SourceMap::default());
    let fm = cm.new_source_file(src);
    let comments = SingleThreadedComments::default();
    let (target, syntax) = (
        if alt {
            EsVersion::Es5
        } else {
            EsVersion::latest()
        },
        syntax_of(path, alt),
    );
    let lexer = Lexer::new(
        syntax,
        target,
        StringInput::new(&fm.src, fm.start_pos, fm.end_pos),
        Some(&comments),
    );
    let mut parser = Parser::new_from(lexer);
    // The second configuration reads TypeScript and `.mjs` files as modules and other JavaScript as a script.
    let module = matches!(syntax, Syntax::Typescript(_)) || path.ends_with(".mjs");
    let result = match (alt, module) {
        (false, _) => parser.parse_program(),
        (true, true) => parser.parse_module().map(Program::Module),
        (true, false) => parser.parse_script().map(Program::Script),
    };
    let errors = parser.take_errors();
    drop(parser);
    // Copied out of the borrow before the generator takes comments.
    let (leading, trailing): (BTreeMap<_, _>, BTreeMap<_, _>) = {
        let (leading, trailing) = comments.borrow_all();
        (
            leading.iter().map(|(k, v)| (*k, v.clone())).collect(),
            trailing.iter().map(|(k, v)| (*k, v.clone())).collect(),
        )
    };
    let mut text = format!(
        "{result:#?}\nerrors: {errors:#?}\nleading: {leading:#?}\ntrailing: {trailing:#?}\n"
    );
    if let Ok(program) = &result {
        // The default output and the minified one, then both again with every other option of the generator
        // turned from its default, so the reference also checks the branches those options take.
        for (minify, extra) in [(false, false), (true, false), (false, true), (true, true)] {
            let mut cfg = Config::default().with_minify(minify).with_target(target);
            if extra {
                cfg.target = EsVersion::Es3;
                cfg.ascii_only = true;
                cfg.inline_script = true;
                cfg.omit_last_semi = true;
                cfg.emit_assert_for_import_attributes = true;
                cfg.reduce_escaped_newline = false;
            }
            let before = snapshot(&comments);
            let (mut buf, mut srcmap, mut scopes) = (Vec::new(), Vec::new(), Vec::new());
            let emitted = {
                let mut emitter = Emitter {
                    cfg,
                    cm: cm.clone(),
                    comments: if minify { None } else { Some(&comments) },
                    wr: JsWriter::new_with_scopes(
                        cm.clone(),
                        "\n",
                        &mut buf,
                        Some(&mut srcmap),
                        Some(&mut scopes),
                    ),
                };
                emitter.emit_program(program)
            };
            text.push_str(&format!(
                "code (minify {minify}, extra {extra}): {emitted:?}
{}
",
                String::from_utf8_lossy(&buf)
            ));
            // The source map entries and the scopes, which only a writer that records them reaches.
            let entries: Vec<String> = srcmap
                .iter()
                .map(|(pos, lc)| format!("{}:{}:{}", pos.0, lc.line, lc.col))
                .collect();
            text.push_str(&format!(
                "srcmap: {}\nscopes: {scopes:?}\n",
                entries.join(" ")
            ));
            // rt: a writer that records neither prints the same code, and takes the other side of every check for
            // a source map or for scopes.
            let mut plain = Vec::new();
            let mut emitter = Emitter {
                cfg,
                cm: cm.clone(),
                comments: if minify { None } else { Some(&before) },
                wr: JsWriter::new(cm.clone(), "\n", &mut plain, None),
            };
            assert_eq!(
                emitter.emit_program(program).is_ok(),
                emitted.is_ok(),
                "{path}"
            );
            assert!(
                plain == buf,
                "{path}: the code differs without a source map"
            );
        }
    }
    text
}

/// A copy of `comments` that printing does not take from: the generator takes each comment it prints.
fn snapshot(comments: &SingleThreadedComments) -> SingleThreadedComments {
    let copy = SingleThreadedComments::default();
    let (leading, trailing) = comments.borrow_all();
    for (pos, list) in leading.iter() {
        copy.add_leading_comments(*pos, list.clone());
    }
    for (pos, list) in trailing.iter() {
        copy.add_trailing_comments(*pos, list.clone());
    }
    copy
}

/// The stack of each parse: deep enough for the deepest fixture in a build without optimization.
const STACK: usize = 256 << 20;

/// A fixture whose text in the copy differs on purpose: a defect of SWC fixed here (`docs/origin.md`, fix log).
struct Divergence {
    /// The SHA-256 of the original's text, as `reference.tsv` records it.
    original: String,
    /// The SHA-256 of the copy's text.
    sha: String,
    /// The length of the copy's text.
    len: String,
}

/// The rows of `tests/data/divergences.tsv`: the path, the original's SHA-256, the copy's SHA-256 and length, and the
/// name of the change: a fix, which its row in the fix log of `docs/origin.md` quotes, or `nesting-limit`, the limit
/// of 006 FR-003 that rt adds (research R4).
fn divergences(root: &Path) -> BTreeMap<String, Divergence> {
    let table =
        fs::read_to_string(root.join("tests/data/divergences.tsv")).expect("the divergences");
    table
        .lines()
        .map(|line| {
            let [path, original, sha, len, defect] = line.split('\t').collect::<Vec<_>>()[..]
            else {
                panic!("a malformed line: {line}")
            };
            assert!(!defect.is_empty(), "{path}: the defect of a divergence");
            let divergence = Divergence {
                original: original.to_owned(),
                sha: sha.to_owned(),
                len: len.to_owned(),
            };
            (path.to_owned(), divergence)
        })
        .collect()
}

/// The fixtures are split among this many tests, which run at the same time.
const PARTS: usize = 4;

#[test]
fn the_fixtures_of_part_1_parse_as_in_the_original() {
    parse_as_in_the_original(0);
}

#[test]
fn the_fixtures_of_part_2_parse_as_in_the_original() {
    parse_as_in_the_original(1);
}

#[test]
fn the_fixtures_of_part_3_parse_as_in_the_original() {
    parse_as_in_the_original(2);
}

#[test]
fn the_fixtures_of_part_4_parse_as_in_the_original() {
    parse_as_in_the_original(3);
}

/// Checks one of every [`PARTS`] fixtures, from the one numbered `part`.
fn parse_as_in_the_original(part: usize) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let reference =
        fs::read_to_string(root.join("tests/data/reference.tsv")).expect("the recorded outputs");
    let divergences = divergences(root);
    let differ_dir = root.join("../../target/swc-copy");
    let mut differ = Vec::new();
    let mut cases = 0;
    for line in reference.lines().skip(part).step_by(PARTS) {
        let [path, sha, len] = line.split('\t').collect::<Vec<_>>()[..] else {
            panic!("a malformed line: {line}")
        };
        let (fixture, alt) = path
            .strip_suffix("#alt")
            .map_or((path, false), |fixture| (fixture, true));
        let src = String::from_utf8_lossy(
            &fs::read(root.join("tests").join(fixture)).expect("a fixture"),
        )
        .into_owned();
        // The original grows its stack with `stacker`; the copy parses on a thread with a large one (R4).
        let owned_path = fixture.to_owned();
        let text = std::thread::Builder::new()
            .stack_size(STACK)
            .spawn(move || record(&src, &owned_path, alt))
            .expect("a parser thread")
            .join()
            .expect("the parse");
        let (sha, len) = match divergences.get(path) {
            Some(divergence) => {
                assert_eq!(
                    divergence.original, sha,
                    "{path}: the original's text the divergence starts from"
                );
                (divergence.sha.as_str(), divergence.len.as_str())
            }
            None => (sha, len),
        };
        if xtask::sha256::hex(text.as_bytes()) != sha || text.len().to_string() != len {
            let out = differ_dir.join(format!("{path}.debug"));
            fs::create_dir_all(out.parent().expect("a parent")).expect("the output folder");
            fs::write(&out, &text).expect("the output");
            differ.push(path.to_owned());
        }
        cases += 1;
    }
    assert!(cases * PARTS > 11_900, "{cases} fixtures in this part");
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
