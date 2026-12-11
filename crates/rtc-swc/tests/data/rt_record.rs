//! The recorder of the reference outputs of `rtc-swc` (006 research R4). `record.sh` copies it into the pinned SWC
//! checkout as an example of `swc_ecma_parser` and runs it there, with SWC's own lock file, on the fixtures under
//! `crates/rtc-swc/tests/fixtures`. For each fixture it writes `<out>/<path>.debug`: the pretty `Debug` text of the
//! parse result, of the recovered errors and of the comments by position. `tests/swc_reference.rs` builds the same
//! text with the copy, so this file and that test choose the syntax with the same rule.
//!
//! Usage: `cargo run --release --locked -p swc_ecma_parser --example rt_record -- <fixtures> <out>`

use std::{collections::BTreeMap, fs, path::Path};

use swc_common::{comments::SingleThreadedComments, BytePos};
use swc_ecma_ast::EsVersion;
use swc_ecma_parser::{lexer::Lexer, EsSyntax, Parser, StringInput, Syntax, TsSyntax};

fn syntax_of(path: &str) -> Syntax {
    let ext = path.rsplit('.').next().unwrap_or_default();
    match ext {
        "ts" | "mts" | "cts" => Syntax::Typescript(TsSyntax {
            decorators: true,
            dts: path.ends_with(".d.ts") || path.ends_with(".d.mts") || path.ends_with(".d.cts"),
            ..Default::default()
        }),
        "tsx" => Syntax::Typescript(TsSyntax { tsx: true, decorators: true, ..Default::default() }),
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

fn record(src: &str, path: &str) -> String {
    let comments = SingleThreadedComments::default();
    let end = BytePos(1 + u32::try_from(src.len()).expect("a fixture under 4 GiB"));
    let lexer = Lexer::new(syntax_of(path), EsVersion::latest(), StringInput::new(src, BytePos(1), end), Some(&comments));
    let mut parser = Parser::new_from(lexer);
    let result = parser.parse_program();
    let errors = parser.take_errors();
    drop(parser);
    let (leading, trailing) = comments.take_all();
    let leading: BTreeMap<_, _> = leading.take().into_iter().collect();
    let trailing: BTreeMap<_, _> = trailing.take().into_iter().collect();
    format!("{result:#?}\nerrors: {errors:#?}\nleading: {leading:#?}\ntrailing: {trailing:#?}\n")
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
        let target = out.join(format!("{rel}.debug"));
        fs::create_dir_all(target.parent().expect("a parent")).expect("the output folder");
        fs::write(target, record(&src, &rel)).expect("the output");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (root, out) = (Path::new(&args[1]), Path::new(&args[2]));
    walk(root, root, out);
}
