//! `rt fmt` over files on disk and over its standard input (063 FR-001, FR-002).

mod support;

use std::fs;
use std::io::Write as _;
use std::process::{Command, Stdio};

use support::{Project, Ran};

const LOOSE: &str = "const a=1\nexport {a}\n";
const NEAT: &str = "const a = 1;\nexport { a };\n";

fn read(project: &Project, path: &str) -> String {
    fs::read_to_string(project.0.join(path)).expect("the file")
}

#[test]
fn the_files_of_the_project_are_formatted() {
    let project = Project::app(&[
        ("src/main.ts", LOOSE),
        ("src/page.tsx", "export const p=<b>hi</b>\n"),
        ("src/good.ts", NEAT),
        ("tests/a.test.ts", LOOSE),
        ("target/out.ts", LOOSE),
        ("node_modules/x/index.ts", LOOSE),
        (".rt/types/x.ts", LOOSE),
        ("src/env.d.ts", "declare const a:number\n"),
        ("README.md", "a=1"),
    ]);
    let listed = "src/main.ts\nsrc/page.tsx\ntests/a.test.ts\n";
    let note = "3 of 4 files are not formatted; `rt fmt` formats them\n";
    assert_eq!(project.rt("fmt --check"), Ran::new(1, listed, note));
    assert_eq!(read(&project, "src/main.ts"), LOOSE, "--check writes nothing");
    assert_eq!(project.rt("fmt"), Ran::new(0, "", "formatted 3 of 4 files\n"));
    assert_eq!(read(&project, "src/main.ts"), NEAT);
    assert_eq!(read(&project, "src/page.tsx"), "export const p = <b>hi</b>;\n");
    for left in ["target/out.ts", "node_modules/x/index.ts", ".rt/types/x.ts"] {
        assert_eq!(read(&project, left), LOOSE, "{left}");
    }
    assert_eq!(project.rt("fmt"), Ran::new(0, "", "4 files are formatted\n"));
    assert_eq!(project.rt("fmt --check"), Ran::new(0, "", "4 files are formatted\n"));
    assert_eq!(project.rt("fmt --check --quiet"), Ran::new(0, "", ""));
}

#[test]
fn paths_need_no_project() {
    let project = Project::new(&[("a/one.ts", LOOSE), ("a/two.ts", LOOSE), ("b.ts", LOOSE), ("c.d.ts", "type A=1\n")]);
    assert_eq!(project.rt("fmt a a/one.ts c.d.ts"), Ran::new(0, "", "formatted 3 of 3 files\n"));
    assert_eq!((read(&project, "b.ts"), read(&project, "c.d.ts")), (LOOSE.to_owned(), "type A = 1;\n".to_owned()));
    assert_eq!(project.rt("-C a fmt ../b.ts").err, "formatted 1 of 1 file\n");
    assert_eq!(read(&project, "b.ts"), NEAT);
    let ran = project.rt("fmt");
    assert!(ran.code == 78 && ran.err.starts_with("error: there is no `rt.toml`"), "{ran:?}");
}

#[test]
fn a_path_with_nothing_to_format_is_an_error() {
    let project = Project::new(&[("a/x.txt", ""), ("b.ts", LOOSE)]);
    for (path, why) in [("missing.ts", "No such file"), ("a", "it has no TypeScript file"), ("a/x.txt", "it has no")] {
        let ran = project.rt(&format!("fmt b.ts {path}"));
        assert_eq!(ran.code, 78, "{ran:?}");
        assert!(ran.err.starts_with(&format!("error: cannot format `{path}`: {why}")), "{ran:?}");
    }
    assert_eq!(read(&project, "b.ts"), LOOSE, "nothing is written before every path is known");
}

#[test]
fn a_file_with_a_syntax_error_stays_and_the_others_are_formatted() {
    let project = Project::app(&[("src/bad.ts", "const = 1;\n"), ("src/main.ts", LOOSE)]);
    project.write("src/bytes.ts", b"const a=\"\xff\";\n");
    let ran = project.rt("fmt");
    assert_eq!((ran.code, ran.out.as_str()), (1, ""));
    assert!(ran.err.starts_with("error[syntax::") && ran.err.contains(" --> src/bad.ts:1:7"), "{}", ran.err);
    assert!(ran.err.contains("error[syntax::invalid-utf8]"), "{}", ran.err);
    assert!(ran.err.ends_with("\nformatted 1 of 3 files\n"), "{}", ran.err);
    assert_eq!((read(&project, "src/bad.ts").as_str(), read(&project, "src/main.ts").as_str()), ("const = 1;\n", NEAT));
    let ran = project.rt("fmt --check");
    assert!(ran.code == 1 && ran.out.is_empty() && !ran.err.contains("are formatted"), "{ran:?}");
}

#[test]
fn a_file_that_cannot_be_written_is_an_error_of_the_machine() {
    let project = Project::app(&[("src/main.ts", LOOSE)]);
    let path = project.0.join("src/main.ts");
    let mut rights = fs::metadata(&path).expect("the file").permissions();
    rights.set_readonly(true);
    fs::set_permissions(&path, rights).expect("read only");
    let ran = project.rt("fmt");
    // The superuser writes it all the same.
    if fs::OpenOptions::new().write(true).open(&path).is_ok() {
        assert_eq!(ran.code, 0);
    } else {
        assert!(ran.code == 3 && ran.err.starts_with("error: cannot write `src/main.ts`: "), "{ran:?}");
    }
}

/// `rt fmt` with these bytes in its standard input.
fn piped(line: &str, input: &[u8]) -> Ran {
    let mut command = Command::new(env!("CARGO_BIN_EXE_rt"));
    command.args(line.split_whitespace()).current_dir(std::env::temp_dir());
    let mut child =
        command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().expect("rt starts");
    child.stdin.take().expect("an input").write_all(input).expect("rt reads");
    Ran::of(&child.wait_with_output().expect("rt ends"))
}

#[test]
fn the_standard_input_goes_to_the_standard_output() {
    assert_eq!(piped("fmt --stdin", LOOSE.as_bytes()), Ran::new(0, NEAT, ""));
    assert_eq!(piped("fmt --stdin src/x.tsx", b"const a=<b/>"), Ran::new(0, "const a = <b />;\n", ""));
    assert_eq!(piped("fmt --stdin --check", NEAT.as_bytes()), Ran::new(0, "", ""));
    assert_eq!(piped("fmt --stdin --check x.ts", LOOSE.as_bytes()), Ran::new(1, "x.ts\n", ""));
    let ran = piped("fmt --stdin", b"const = 1;");
    assert!(ran.code == 1 && ran.out.is_empty() && ran.err.contains(" --> stdin.ts:1:7"), "{ran:?}");
    let ran = piped("fmt --stdin a.ts b.ts", b"");
    assert!(ran.code == 2 && ran.err.starts_with("error: `--stdin` reads one file"), "{ran:?}");
}
