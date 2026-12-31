//! `rt test`, `rt test --doc` and `rt bench` with the programs that they build.

#![cfg(target_os = "linux")]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use rt_e2e::toolchain::Toolchain;

static TOOLCHAIN: LazyLock<Toolchain> = LazyLock::new(|| Toolchain::install(Path::new(env!("CARGO_TARGET_TMPDIR"))));

/// A copy of the project of the tests, already built, in a folder of its own.
fn project(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("testing").join(name);
    let _ = fs::remove_dir_all(&folder);
    let executable = TOOLCHAIN.program("tested", &folder);
    executable.ancestors().nth(2).expect("the folder of the project").to_path_buf()
}

/// What `rt` prints in a project, and its exit code.
fn rt(project: &Path, line: &str) -> (Option<i32>, String, String) {
    let output = TOOLCHAIN.rt().args(line.split_whitespace()).current_dir(project).output().expect("rt runs");
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    (output.status.code(), text(&output.stdout), text(&output.stderr))
}

#[test]
fn the_tests_run_and_the_one_that_fails_says_why() {
    let project = project("tests");
    let (code, out, err) = rt(&project, "test --seed 7");
    assert_eq!(code, Some(1), "{out}{err}");
    for wanted in ["FAILED  src/sum.test.ts", "ok      tests/apart.ts", "> adds wrong", "2 passed, 1 failed", "seed 7"]
    {
        assert!(out.contains(wanted), "{wanted} is not in\n{out}{err}");
    }
    assert!(out.contains("1 snapshot written"), "{out}");
    let (code, out, err) = rt(&project, "test tests");
    assert_eq!(code, Some(0), "{out}{err}");
    assert!(!out.contains("snapshot"), "{out}");
}

/// A test that writes numbers of `Math.random`, which its seed decides, and the order of the keys of a table, which it
/// does not. It fails, so that its text is shown.
const ORDER: &str = r#"import { HashMap } from "rt:collections";
import { expect, test } from "rt:test";

test("shows the order", () => {
  const table = new HashMap<i32, i32>();
  for (let key: i32 = 0; key < 100; key += 1) {
    table.set(key, key);
  }
  console.log([Math.random(), Math.random(), ...table.keys()].join("|"));
  expect(table.size).toBe(0);
});
"#;

#[test]
fn a_seed_fixes_what_is_random() {
    let project = project("seeded");
    fs::write(project.join("tests/order.ts"), ORDER).expect("the test of the order");
    let order = |line: &str| {
        let (code, out, err) = rt(&project, line);
        assert_eq!(code, Some(1), "{out}{err}");
        let written = out.lines().map(str::trim).find(|text| text.split('|').count() == 102);
        let written = written.unwrap_or_else(|| panic!("no order in\n{out}{err}"));
        let mut parts: Vec<String> = written.split('|').map(str::to_owned).collect();
        let keys = parts.split_off(2);
        (parts, keys)
    };
    let (random, keys) = order("test tests/order.ts --seed 7");
    assert_eq!(order("test tests/order.ts --seed 7"), (random.clone(), keys.clone()));
    let (others, same) = order("test tests/order.ts --seed 8");
    assert_ne!(others, random);
    assert_eq!(same, keys);
}

/// A test that fails after it writes to both outputs.
const WRITER: &str = r#"import { expect, test } from "rt:test";

test("writes", () => {
  console.log("one");
  console.error("two");
  console.log("three");
  expect(1).toBe(2);
});
"#;

#[test]
fn a_test_that_fails_shows_what_it_wrote_to_both_outputs() {
    let project = project("writer");
    fs::write(project.join("tests/writer.ts"), WRITER).expect("the test that writes");
    let (code, out, err) = rt(&project, "test tests/writer.ts");
    assert_eq!(code, Some(1), "{out}{err}");
    assert!(out.contains("  it wrote:\n    one\n    two\n    three\n"), "{out}{err}");
}

const SKIPPED: &str = "import { test } from \"rt:test\";\n\ntest(\"waits\", (t) => t.skip(\"it is slow\"));\n";

#[test]
fn a_file_has_hooks_and_doubles_and_leaves_no_test_out() {
    let project = project("doubles");
    fs::write(project.join("tests/doubles.ts"), include_str!("testing/doubles.ts")).expect("the test of the doubles");
    let (code, out, err) = rt(&project, "test tests/doubles.ts");
    assert_eq!(code, Some(0), "{out}{err}");
    assert!(out.contains("4 passed"), "{out}{err}");
    fs::write(project.join("tests/skipped.ts"), SKIPPED).expect("the test that is left out");
    let (code, out, err) = rt(&project, "test tests/skipped.ts");
    assert_eq!(code, Some(1), "{out}{err}");
    assert!(out.contains("it is slow") && out.contains("1 failed"), "{out}{err}");
}

#[test]
fn the_coverage_is_the_one_counted_by_hand() {
    let project = project("coverage");
    let (code, out, err) = rt(&project, "test --coverage");
    assert_eq!(code, Some(1), "{out}{err}");
    let report = fs::read_to_string(project.join(".rt/coverage/lcov.info")).expect("the report");
    // The two tests call `sum` once each, nothing calls `half`, and no test imports `main.ts`.
    let sum = "SF:src/sum.ts\nFN:8,sum:8\nFN:19,half:19\nFNDA:2,sum:8\nFNDA:0,half:19\nFNF:2\nFNH:1\nBRF:0\nBRH:0\n\
               DA:9,2\nDA:20,0\nLF:2\nLH:1\nend_of_record\n";
    assert!(report.contains(sum), "{report}");
    assert!(report.contains("SF:src/main.ts\nFNF:0\nFNH:0\nBRF:0\nBRH:0\nDA:3,0\nLF:1\nLH:0\n"), "{report}");
    assert!(!report.contains("sum.test.ts"), "{report}");
    assert!(project.join(".rt/coverage/index.html").is_file());
}

#[test]
fn an_example_that_fails_fails_the_run() {
    let (code, out, err) = rt(&project("examples"), "test --doc");
    assert_eq!(code, Some(1), "{out}{err}");
    for wanted in ["example of half", "this example is wrong", "1 passed, 1 failed"] {
        assert!(out.contains(wanted), "{wanted} is not in\n{out}{err}");
    }
}

#[test]
fn a_benchmark_that_gets_slower_is_told() {
    let project = project("benches");
    let (code, out, err) = rt(&project, "bench --save first");
    assert_eq!(code, Some(0), "{out}{err}");
    let path = project.join("benches/loop.bench.ts");
    let slower = fs::read_to_string(&path).expect("the benchmark").replace("TURNS = 1_000", "TURNS = 2_000");
    fs::write(&path, slower).expect("the slower benchmark");
    let (code, out, err) = rt(&project, "bench --compare first");
    assert_eq!(code, Some(0), "{out}{err}");
    assert!(out.contains("% slower"), "{out}{err}");
}
