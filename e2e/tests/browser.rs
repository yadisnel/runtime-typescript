//! `rt:test/browser` with Chromium and Firefox: the tests of `e2e/programs/browser` drive both.

#![cfg(target_os = "linux")]

use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::{env, fs};

use rt_e2e::toolchain::Toolchain;

static TOOLCHAIN: LazyLock<Toolchain> = LazyLock::new(|| Toolchain::install(Path::new(env!("CARGO_TARGET_TMPDIR"))));

/// A copy of the project of the tests, already built, in a folder of its own.
fn project(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("browser").join(name);
    let _ = fs::remove_dir_all(&folder);
    let executable = TOOLCHAIN.program("browser", &folder);
    executable.ancestors().nth(2).expect("the folder of the project").to_path_buf()
}

/// What `rt` prints in a project, and its exit code.
fn rt(project: &Path, line: &str) -> (Option<i32>, String) {
    let output = TOOLCHAIN.rt().args(line.split_whitespace()).current_dir(project).output().expect("rt runs");
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    (output.status.code(), text(&output.stdout) + &text(&output.stderr))
}

#[test]
fn the_pages_of_an_application_are_tested_in_both_browsers() {
    let project = project("pages");
    let (code, out) = rt(&project, "test tests/sign_up.test.ts");
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("10 passed, 0 failed") && out.contains("2 snapshots written"), "{out}");
    // The images are there now, and the pages are the same.
    let (code, out) = rt(&project, "test tests/sign_up.test.ts");
    assert_eq!(code, Some(0), "{out}");
    assert!(!out.contains("snapshot"), "{out}");
    let main = project.join("src/main.ts");
    let other = fs::read_to_string(&main).expect("the application").replace("Create account", "Make an account");
    fs::write(&main, other).expect("the application");
    let (code, out) = rt(&project, "test tests/sign_up.test.ts --filter screenshots");
    assert_eq!(code, Some(1), "{out}");
    for wanted in
        ["pixels of 921600 are different", "the-form-chromium-difference.png", "the-form-firefox-received.png"]
    {
        assert!(out.contains(wanted), "{wanted} is not in\n{out}");
    }
    let (code, out) = rt(&project, "test tests/sign_up.test.ts --filter screenshots -u");
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("2 snapshots changed"), "{out}");
}

#[test]
fn each_symbol_does_what_it_promises_in_both_browsers() {
    let project = project("symbols");
    let (code, out) = rt(&project, "test tests/symbols.test.ts");
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("26 passed, 0 failed") && out.contains("4 snapshots written"), "{out}");
    // The box is a twentieth of the window, which is within the room of one of the two tests.
    let main = project.join("src/main.ts");
    let other = fs::read_to_string(&main).expect("the application").replace("background: teal", "background: maroon");
    fs::write(&main, other).expect("the application");
    let (code, out) = rt(&project, "test tests/symbols.test.ts --filter box");
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("2 passed, 2 failed") && out.contains("pixels of 76800 are different"), "{out}");
}

#[test]
fn a_browser_with_a_window_needs_a_screen() {
    let output = TOOLCHAIN
        .rt()
        .args(["test", "tests/window.test.ts"])
        .current_dir(project("window"))
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .expect("rt runs");
    let out = String::from_utf8_lossy(&output.stdout) + String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{out}");
    assert!(out.contains("2 passed, 0 failed"), "{out}");
}

#[test]
fn a_browser_that_did_not_start_is_asked_for_again_by_the_next_test() {
    let project = project("again");
    let program = project.join("browser.sh");
    // It ends at once the first time, and then it is the browser of the machine.
    let code = "#!/bin/sh\nif mkdir \"$0.begun\" 2>/dev/null; then echo 'not yet' >&2; exit 1; fi\n\
                for name in \"$REAL_BROWSER\" chromium chromium-browser google-chrome-stable google-chrome; do\n\
                  if command -v \"$name\" >/dev/null; then exec \"$name\" \"$@\"; fi\ndone\nexit 1\n";
    fs::write(&program, code).expect("a program");
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).expect("a program that runs");
    let output = TOOLCHAIN
        .rt()
        .args(["test", "tests/again.test.ts"])
        .current_dir(&project)
        .env("REAL_BROWSER", env::var_os("RT_CHROMIUM").unwrap_or_default())
        .env("RT_CHROMIUM", &program)
        .output()
        .expect("rt runs");
    let out = String::from_utf8_lossy(&output.stdout) + String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{out}");
    assert!(out.contains("2 passed, 0 failed"), "{out}");
}

#[test]
fn each_rule_of_accessibility_tells_its_page_and_not_the_mended_one() {
    let (code, out) = rt(&project("rules"), "test tests/a11y.test.ts");
    assert_eq!(code, Some(0), "{out}");
    // The 56 rules in the two browsers.
    assert!(out.contains("112 passed, 0 failed"), "{out}");
}

#[test]
fn a_test_that_fails_leaves_its_page() {
    let project = project("failing");
    let (code, out) = rt(&project, "test tests/failing");
    assert_eq!(code, Some(1), "{out}");
    let error = "[ERR_TEST_BROWSER]: getByText(\"Nowhere\").click(): nothing in the page is that";
    assert!(out.contains(error), "{out}");
    let folder = ".rt/test-traces/tests/failing/late.test.ts/waits-for-nothing/1";
    for name in ["trace.html", "trace.json", "console.txt", "screenshot.png"] {
        assert!(out.contains(&format!("{folder}/{name}")), "{name} is not in\n{out}");
        assert!(project.join(folder).join(name).is_file(), "{name}");
    }
    let console = fs::read_to_string(project.join(folder).join("console.txt")).expect("the console");
    assert!(console.contains(" log: ready 1"), "{console}");
}
