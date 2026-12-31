//! The external programs of `cargo xtask strict-suite`: `rt build`, the official compiler, the
//! reference engine and the pinned downloads, each replaced by a small script that behaves as the real one does.

use std::path::{Path, PathBuf};

use xtask::strict_suite::{
    Compiler, NodeReference, OfficialChecker, Reference, RtCompiler, Tsc, make_project, pinned_node, pinned_tsc,
};

fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rt-strict-tools-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("folder");
    dir
}

/// Writes an executable script.
fn script(path: &Path, text: &str) -> PathBuf {
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("folder");
    std::fs::write(path, text).expect("write");
    assert!(std::process::Command::new("chmod").arg("+x").arg(path).status().expect("chmod").success());
    path.to_path_buf()
}

/// A program source in `dir`.
fn source(dir: &Path, text: &str) -> PathBuf {
    let path = dir.join("program.ts");
    std::fs::write(&path, text).expect("write");
    path
}

/// `rt build --jobs 1 --out <dir> [--release]`: rejects a `src/main.ts` that says `reject`, leaves no program for `no program`,
/// otherwise writes one that prints `built` and, in release, `release`, beside the lists of what it holds.
const FAKE_RT: &str = r#"#!/bin/bash
[ "$1" = "build" ] && [ "$2 $3 $4" = "--jobs 1 --out" ] || { echo "usage" >&2; exit 2; }
[ -f rt.toml ] && [ -f tsconfig.json ] && [ -f rt-env.d.ts ] || { echo "not a project" >&2; exit 2; }
grep -q reject src/main.ts && { echo "error[strict::eval]: rejected" >&2; exit 1; }
mkdir -p "$5"
touch "$5/strict.licenses.txt" "$5/strict.sbom.json"
grep -q "no program" src/main.ts && exit 0
printf '#!/bin/bash\necho built\n' > "$5/strict"
[ "$6" = "--release" ] && echo 'echo release' >> "$5/strict"
chmod +x "$5/strict"
"#;

#[test]
fn rt_builds_a_project_from_the_templates() {
    let dir = temp("rt");
    let rt = RtCompiler { rt: script(&dir.join("rt"), FAKE_RT) };
    let built = rt.build(&source(&dir, "// fine\n"), &dir.join("work-1"), false).expect("built");
    let output = std::process::Command::new(&built).output().expect("runs");
    assert_eq!(String::from_utf8_lossy(&output.stdout), "built\n");
    let release = rt.build(&source(&dir, "// fine\n"), &dir.join("work-2"), true).expect("built");
    let output = std::process::Command::new(&release).output().expect("runs");
    assert_eq!(String::from_utf8_lossy(&output.stdout), "built\nrelease\n");
    assert_eq!(
        rt.build(&source(&dir, "// reject\n"), &dir.join("work-3"), false),
        Err("error[strict::eval]: rejected\n".to_owned())
    );
    assert!(
        rt.build(&source(&dir, "// no program\n"), &dir.join("work-4"), false).unwrap_err().contains("left no program")
    );
    let missing = RtCompiler { rt: dir.join("no-rt") };
    assert!(missing.build(&source(&dir, "// fine\n"), &dir.join("work-5"), false).unwrap_err().contains("no-rt"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_project_of_several_modules_copies_them_all() {
    let dir = temp("project");
    let row = dir.join("accepted-row");
    std::fs::create_dir_all(&row).expect("folder");
    std::fs::write(row.join("main.ts"), "import { a } from \"./a\";\n").expect("write");
    std::fs::write(row.join("a.ts"), "export const a = 1;\n").expect("write");
    std::fs::create_dir(row.join("shapes")).expect("folder");
    std::fs::write(row.join("shapes/index.ts"), "export const b = 1;\n").expect("write");
    let project = make_project(&dir.join("work"), &row.join("main.ts")).expect("a project");
    for file in ["src/main.ts", "src/a.ts", "src/shapes/index.ts", "rt.toml", "tsconfig.json", "rt-env.d.ts"] {
        assert!(project.join(file).is_file(), "{file}");
    }
    assert!(make_project(&dir.join("work-2"), &dir.join("absent.ts")).unwrap_err().contains("absent.ts"));
    // A folder below a plain file cannot be made, by root either (the Linux tests run as root, where a read-only
    // folder would still be written).
    let locked = dir.join("locked");
    std::fs::write(&locked, "a file").expect("file");
    let refused = make_project(&locked.join("work"), &row.join("main.ts"));
    assert!(refused.unwrap_err().contains("locked"), "a folder that cannot be made");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_official_compiler_reports_its_errors() {
    let dir = temp("tsc");
    let tsc = Tsc {
        exe: script(
            &dir.join("tsc"),
            "#!/bin/bash\n[ \"$1\" = \"-p\" ] && [ \"$3\" = \"--noEmit\" ] || exit 9\ngrep -q bad \"$2/src/main.ts\" && { echo \"error TS2322: bad\"; exit 2; }\nexit 0\n",
        ),
    };
    let good = make_project(&dir.join("good"), &source(&dir, "// fine\n")).expect("a project");
    assert_eq!(tsc.check(&good), Ok(()));
    let bad = make_project(&dir.join("bad"), &source(&dir, "// bad\n")).expect("a project");
    assert!(tsc.check(&bad).unwrap_err().contains("error TS2322"));
    assert!(Tsc { exe: dir.join("no-tsc") }.check(&good).unwrap_err().contains("no-tsc"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// `tsc -p <project> --noEmit false --outDir <js> --rootDir <project>`: copies `src/main.ts` to `<js>/src/main.js`,
/// or fails for a source that says `no emit`; a type check alone (`--noEmit` without `false`) passes.
const FAKE_EMIT: &str = r#"#!/bin/bash
[ "$4" = "false" ] || exit 0
grep -q "no emit" "$2/src/main.ts" && { echo "error TS1: no emit"; exit 2; }
mkdir -p "$6/src" && cp "$2/src/main.ts" "$6/src/main.js"
"#;

/// `node --import <hook> <main.js>`: prints the `// prints:` lines, fails for a program that says `crash`, and checks
/// that the emitted folder is an ES module package.
const FAKE_NODE: &str = r#"#!/bin/bash
[ "$1" = "--import" ] || exit 9
grep -q '"type": "module"' "$(dirname "$(dirname "$3")")/package.json" || { echo "not a module package" >&2; exit 8; }
grep -q crash "$3" && { echo "boom" >&2; exit 1; }
sed -n 's#^// prints: ##p' "$3"
"#;

#[test]
fn the_reference_engine_emits_and_runs_a_program() {
    let dir = temp("node");
    let reference =
        NodeReference { tsc: script(&dir.join("tsc"), FAKE_EMIT), node: script(&dir.join("node"), FAKE_NODE) };
    let run = |tag: &str, text: &str| {
        let work = dir.join(tag);
        let project = make_project(&work, &source(&dir, text)).expect("a project");
        reference.output(&project, &work)
    };
    assert_eq!(run("good", "// prints: one\n// prints: two\n"), Ok("one\ntwo\n".to_owned()));
    assert!(run("no-emit", "// no emit\n").unwrap_err().contains("error TS1"));
    assert!(run("crash", "// crash\n").unwrap_err().contains("boom"));
    let missing = NodeReference { tsc: dir.join("tsc"), node: dir.join("no-node") };
    let work = dir.join("missing");
    let project = make_project(&work, &source(&dir, "// prints: x\n")).expect("a project");
    assert!(missing.output(&project, &work).unwrap_err().contains("no-node"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A stand-in `scripts/fetch-pinned.sh <name> <dir>`: builds the pinned archive locally (with the program the real
/// one holds) and prints its path; fails for a name in the file `fail`, and leaves the program out for one in `empty`.
const FAKE_FETCH: &str = r#"#!/bin/bash
name=$1 dir=$2
grep -qx "$name" fail 2>/dev/null && { echo "checksum mismatch" >&2; exit 1; }
work=$(mktemp -d)
if [ "$name" = typescript ]; then
  mkdir -p "$work/package/lib"
  grep -qx "$name" empty 2>/dev/null || { echo '#!/bin/sh' > "$work/package/lib/tsc"; chmod +x "$work/package/lib/tsc"; }
  tar -czf "$dir/typescript.tgz" -C "$work" package && echo "$dir/typescript.tgz"
else
  mkdir -p "$work/node-v24/bin"
  grep -qx "$name" empty 2>/dev/null || { echo '#!/bin/sh' > "$work/node-v24/bin/node"; chmod +x "$work/node-v24/bin/node"; }
  tar -cJf "$dir/node.tar.xz" -C "$work" node-v24 && echo "$dir/node.tar.xz"
fi
"#;

#[test]
fn the_pinned_tools_are_downloaded_once_and_checked() {
    let root = temp("pinned");
    script(&root.join("scripts/fetch-pinned.sh"), FAKE_FETCH);
    let tsc = pinned_tsc(&root).expect("downloaded");
    assert!(tsc.ends_with("target/tools/typescript/package/lib/tsc"), "{}", tsc.display());
    assert_eq!(pinned_tsc(&root), Ok(tsc), "the second call takes the extracted program");
    let node = pinned_node(&root).expect("downloaded");
    assert!(node.ends_with("bin/node"), "{}", node.display());
    assert_eq!(pinned_node(&root), Ok(node));
    let _ = std::fs::remove_dir_all(root.join("target"));
    std::fs::write(root.join("fail"), "typescript\nnode\n").expect("write");
    assert!(pinned_tsc(&root).unwrap_err().contains("checksum mismatch"));
    assert!(pinned_node(&root).unwrap_err().contains("checksum mismatch"));
    std::fs::remove_file(root.join("fail")).expect("remove");
    std::fs::write(root.join("empty"), "typescript\nnode\n").expect("write");
    assert!(pinned_tsc(&root).unwrap_err().contains("no package/lib/tsc"));
    assert!(pinned_node(&root).unwrap_err().contains("no bin/node"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_command_reports_records_and_fails() {
    use xtask::strict_suite::{Options, command};
    let dir = temp("command");
    let suite = dir.join("suite");
    let file = |path: &str, text: &str| {
        let path = suite.join(path);
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("folder");
        std::fs::write(path, text).expect("write");
    };
    file("MILESTONE", "M0\n");
    file("accepted/accepted-a.ts", "// milestone: M0\n// prints: built\n");
    file("accepted/accepted-b.ts", "// milestone: M1\n// prints: later\n");
    file("rejected/eval.ts", "// milestone: M0\n// reject\n");
    file("rejected/eval.expected", "error[strict::eval]: rejected\n");
    file("rejected/eval.fixed.ts", "// milestone: M0\n");
    let rt = script(&dir.join("rt"), FAKE_RT);
    let tsc = script(&dir.join("tsc"), FAKE_EMIT);
    let node = script(&dir.join("node"), FAKE_NODE);
    let find_node = || Ok(node.clone());
    let record = Options { record: true, ..Options::default() };
    assert_eq!(
        command(&suite, &record, &rt, &tsc, &find_node),
        Ok("strict-suite: wrote the output of 2 accepted programs\n".to_owned())
    );
    let report = command(&suite, &Options::default(), &rt, &tsc, &find_node).expect("the suite passes");
    assert!(report.contains("accepted-b is due at M1"), "{report}");
    assert!(report.ends_with("strict-suite: 2 passed, 0 failed, 1 due later\n"), "{report}");
    file("accepted/accepted-a.out", "other\n");
    let failed = command(&suite, &Options::default(), &rt, &tsc, &find_node).unwrap_err();
    assert!(failed.contains("accepted-a FAILED") && failed.ends_with("1 programs failed"), "{failed}");
    let no_node = || Err("no node".to_owned());
    assert_eq!(command(&suite, &record, &rt, &tsc, &no_node), Err("no node".to_owned()));
    let _ = std::fs::remove_dir_all(&dir);
}
