//! The recorder of the reference outputs of `rtc-swc` (006 research R4). `record.sh` copies it into the pinned SWC
//! checkout as an example of `swc_ecma_parser` and runs it there, with SWC's own lock file, on the fixtures under
//! `crates/rtc-swc/tests/fixtures` (SWC's
//! fixtures) and `crates/rtc-swc/tests/found` (inputs the fuzz target found). For each fixture it writes `<out>/<path>.debug` and, with the second syntax configuration,
//! `<out>/<path>#alt.debug`: the pretty `Debug` text of the parse result, of the recovered errors and of the comments
//! by position. `tests/swc_reference.rs` builds the same
//! text with the copy, so this file and that test choose the syntax with the same rule.
//!
//! Usage: `cargo run --release --locked -p swc_ecma_codegen --example rt_record -- <crates/rtc-swc/tests> <out>`

use std::{collections::BTreeMap, fs, path::Path};

use swc_common::{comments::SingleThreadedComments, sync::Lrc, FileName, SourceMap};
use swc_ecma_codegen::{text_writer::JsWriter, Config, Emitter};
use swc_ecma_ast::{EsVersion, Program};
use swc_ecma_parser::{lexer::Lexer, EsSyntax, Parser, StringInput, Syntax, TsSyntax};

/// The syntax of a fixture: `alt` is the second configuration, which flips JSX and the options the first leaves
/// off, to reach the parser's other paths.
fn syntax_of(path: &str, alt: bool) -> Syntax {
    let ext = path.rsplit('.').next().unwrap_or_default();
    let dts = path.ends_with(".d.ts") || path.ends_with(".d.mts") || path.ends_with(".d.cts");
    let jsx = ext == "jsx" || path.split('/').any(|folder| folder == "jsx");
    match (ext, alt) {
        ("ts" | "mts" | "cts", false) => Syntax::Typescript(TsSyntax { decorators: true, dts, ..Default::default() }),
        ("tsx", false) => Syntax::Typescript(TsSyntax { tsx: true, decorators: true, ..Default::default() }),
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
    let fm = cm.new_source_file(Lrc::new(FileName::Anon), src.to_owned());
    let comments = SingleThreadedComments::default();
    let (target, syntax) = (if alt { EsVersion::Es5 } else { EsVersion::latest() }, syntax_of(path, alt));
    let lexer = Lexer::new(syntax, target, StringInput::from(&*fm), Some(&comments));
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
    let mut text = format!("{result:#?}\nerrors: {errors:#?}\nleading: {leading:#?}\ntrailing: {trailing:#?}\n");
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
            let (mut buf, mut srcmap, mut scopes) = (Vec::new(), Vec::new(), Vec::new());
            let emitted = {
                let mut emitter = Emitter {
                    cfg,
                    cm: cm.clone(),
                    comments: if minify { None } else { Some(&comments) },
                    wr: JsWriter::new_with_scopes(cm.clone(), "\n", &mut buf, Some(&mut srcmap), Some(&mut scopes)),
                };
                emitter.emit_program(program)
            };
            text.push_str(&format!("code (minify {minify}, extra {extra}): {emitted:?}
{}
", String::from_utf8_lossy(&buf)));
            // The source map entries and the scopes, which only a writer that records them reaches.
            let entries: Vec<String> = srcmap.iter().map(|(pos, lc)| format!("{}:{}:{}", pos.0, lc.line, lc.col)).collect();
            text.push_str(&format!("srcmap: {}\nscopes: {scopes:?}\n", entries.join(" ")));
        }
    }
    text
}

fn walk(root: &Path, dir: &Path, out: &Path) {
    let mut entries: Vec<_> = fs::read_dir(dir).expect("a fixture folder").map(|e| e.expect("an entry").path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            walk(root, &path, out);
            continue;
        }
        let rel = path.strip_prefix(root).expect("under the root").to_string_lossy().into_owned();
        let src = String::from_utf8_lossy(&fs::read(&path).expect("a fixture")).into_owned();
        for (suffix, alt) in [("", false), ("#alt", true)] {
            let target = out.join(format!("{rel}{suffix}.debug"));
            fs::create_dir_all(target.parent().expect("a parent")).expect("the output folder");
            // An input on which the original panics is named and left unrecorded: it belongs in the regressions of
            // the fuzz target, where the copy must not panic, and not among the texts the copy must match.
            match std::panic::catch_unwind(|| record(&src, &rel, alt)) {
                Ok(text) => fs::write(target, text).expect("the output"),
                Err(_) => eprintln!("PANIC {rel}{suffix}"),
            }
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (tests, out) = (Path::new(&args[1]), Path::new(&args[2]));
    for folder in ["fixtures", "found"] {
        walk(tests, &tests.join(folder), out);
    }
}
