//! `rt test` and `rt bench` until they have a program to run (055 FR-002, FR-009): `e2e/` runs real ones, on Linux.

mod support;

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use support::{Project, Ran};

#[test]
fn a_project_without_tests_is_told() {
    let project = Project::app(&[("src/main.ts", "console.log(1);\n")]);
    assert_eq!(project.rt("test"), Ran::new(1, "", "error: there are no tests here\n"));
    assert_eq!(project.rt("bench"), Ran::new(1, "", "error: there are no benchmarks here\n"));
    assert_eq!(project.rt("test --doc"), Ran::new(1, "", "error: there are no examples here\n"));
}

#[test]
fn a_path_without_tests_is_an_error_of_use() {
    let project = Project::app(&[("src/main.ts", "console.log(1);\n"), ("tests/a.ts", "")]);
    let ran = project.rt("test src");
    assert_eq!((ran.code, ran.err.as_str()), (2, "error: cannot run `src`: it has no tests\n"));
    assert_eq!(project.rt("test other").code, 2);
}

#[test]
fn an_option_with_a_wrong_value_is_an_error_of_use() {
    let project = Project::app(&[("tests/a.ts", "")]);
    let wrong = "error: `--seed` takes a number from 1 to 1000000000, not `0`\n";
    assert_eq!(project.rt("test --seed 0"), Ran::new(2, "", wrong));
    let wrong = "error: `--save` takes a name of letters, digits, `-` and `_`, not `a/b`\n";
    assert_eq!(project.rt("bench --save a/b"), Ran::new(2, "", wrong));
}

#[test]
fn a_run_that_nobody_kept_cannot_be_compared() {
    let project = Project::app(&[("benches/a.bench.ts", "")]);
    let missing = "error: there is no run `old`: `rt bench --save old` keeps one\n";
    assert_eq!(project.rt("bench --compare old"), Ran::new(1, "", missing));
}

#[test]
fn an_error_of_a_test_is_a_diagnostic() {
    let project = Project::app(&[("tests/a.ts", "export const one: number = \"one\";\n")]);
    let ran = project.rt("test");
    assert!(ran.code == 1 && format!("{}{}", ran.out, ran.err).contains("tests/a.ts:1:"), "{ran:?}");
}

/// The program of the tests has the pages, the site files and the page of an error besides the handlers, and the only
/// thing wrong with it is the test.
#[test]
fn the_application_of_the_tests_has_its_pages() {
    let layout = "import type { JSX } from \"rt:ui\";\nexport default function Layout({ children }: { children: \
        JSX.Element }): JSX.Element {\n  return <html lang=\"en\"><head></head><body>{children}</body></html>;\n}\n";
    let page = "export function loader() {\n  return { name: \"Ana\" };\n}\nexport default function Home({ data }: { \
        data: { name: string } }) {\n  return <p>{data.name}</p>;\n}\n";
    let robots = "export default function robots() {\n  return { rules: { userAgent: \"*\", allow: \"/\" } };\n}\n";
    let handler = "import type { Ctx } from \"rt:http\";\nexport function GET(ctx: Ctx): Response {\n  return \
        ctx.text(\"one\");\n}\n";
    let test = "import { test, testServer } from \"rt:test\";\ntest(\"the home page\", async () => {\n  const server = \
        await testServer();\n  const status: string = (await server.fetch(\"/\")).status;\n  await \
        server.close();\n});\n";
    let project = Project::app(&[
        ("src/routes/_layout.tsx", layout),
        ("src/routes/_not-found.tsx", "export default function Missing() {\n  return <p>Nothing</p>;\n}\n"),
        ("src/routes/index.tsx", page),
        ("src/routes/robots.ts", robots),
        ("src/routes/users.ts", handler),
        ("tests/home.test.ts", test),
    ]);
    project.write("toolchain/bin/keep", b"");
    fs::copy(env!("CARGO_BIN_EXE_rt"), project.0.join("toolchain/bin/rt")).expect("the program");
    let library = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../std");
    symlink(library, project.0.join("toolchain/std")).expect("the library");
    let ran = project.rt("test");
    let told = format!("{}{}", ran.out, ran.err);
    assert!(ran.code == 1 && told.contains("tests/home.test.ts:4:"), "{told}");
    assert_eq!(told.matches("error[").count(), 1, "{told}");
}
