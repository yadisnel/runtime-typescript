//! The life of an experimental module: off, on with its warning, stabilizing, stable under its new name and on its way
//! out (040 FR-012, FR-013, SC-005, SC-006).

mod support;

use std::fs;

use rt_project::rtx::{Release, Status, parse};
use support::{MANIFEST, Project, Ran};

fn readme(status: &str) -> String {
    format!(
        "+++\nsummary = \"Things to try.\"\nspecification = \"040\"\nentered = \"2026-12-22\"\nsince = \"0.1\"\nstatus = \"{status}\"\n+++\n\n# `rtx:thing`\n\n## Stabilization criteria\n\n- Its API has not changed for one minor release.\n"
    )
}

/// A project that imports `rtx:thing` twice, with `rt` in a toolchain of its own where the module has this status.
fn project(status: &str) -> Project {
    let project = Project::app(&[
        ("src/main.ts", "import \"./other\";\nimport { one } from \"rtx:thing\";\nexport const n: number = one;\n"),
        ("src/other.ts", "import { one } from \"rtx:thing\";\nexport { one };\n"),
        ("toolchain/bin/keep", ""),
        ("toolchain/std/rtx/thing/mod.ts", "export { one } from \"rt:thing\";\n"),
        ("toolchain/std/rtx/thing/README.md", &readme(status)),
        ("toolchain/std/thing/mod.ts", "export const one: number = 1;\n"),
    ]);
    fs::copy(env!("CARGO_BIN_EXE_rt"), project.0.join("toolchain/bin/rt")).expect("the program");
    turn(&project, true);
    project
}

fn turn(project: &Project, on: bool) {
    project.write("rt.toml", format!("{MANIFEST}[features]\nrtx = {on}\n").as_bytes());
}

/// The first line of each diagnostic and its place.
fn found(ran: &Ran) -> Vec<String> {
    let lines: Vec<&str> = ran.err.lines().collect();
    let places = lines.windows(2).filter(|pair| pair[1].trim_start().starts_with("--> "));
    places.map(|pair| format!("{} {}", pair[0], pair[1].trim_start().trim_start_matches("--> "))).collect()
}

#[test]
fn a_module_goes_from_off_to_stable() {
    let project = project("experimental");
    let status = |status: &str| project.write("toolchain/std/rtx/thing/README.md", readme(status).as_bytes());

    turn(&project, false);
    let off = project.rt("check");
    assert_eq!(off.code, 1);
    assert!(found(&off).iter().all(|line| line.starts_with("error[module::rtx-disabled]")), "{}", off.err);

    turn(&project, true);
    let experimental = "warning[module::rtx-experimental]: `rtx:thing` is experimental and may change in any version";
    for name in ["experimental", "stabilizing"] {
        status(name);
        let on = project.rt("check");
        assert_eq!(
            (on.code, found(&on)),
            (0, vec![format!("{experimental} src/main.ts:2:21")]),
            "one warning: {}",
            on.err
        );
        assert_eq!(project.rt("check --deny-warnings").code, 1);
    }

    status("stable in 0.3");
    let stable = project.rt("check");
    let message = "`rtx:thing` is `rt:thing` since 0.3, and the old name will stop working";
    assert_eq!(
        (stable.code, found(&stable)),
        (0, vec![format!("warning[module::rtx-stable]: {message} src/main.ts:2:21")])
    );
    let json = project.rt("check --format json").out;
    assert!(json.contains("\\\"rt:thing\\\""), "the rewrite is in the diagnostic: {json}");
    for path in ["src/main.ts", "src/other.ts"] {
        let text = fs::read_to_string(project.0.join(path)).expect("the file").replace("rtx:", "rt:");
        project.write(path, text.as_bytes());
    }
    assert_eq!(project.rt("check"), Ran::new(0, "", "checked 3 modules: no errors\n"));
}

#[test]
fn a_module_on_its_way_out_says_when() {
    let leaving = found(&project("removed in 0.4").rt("check"));
    assert_eq!(leaving, ["warning[module::rtx-experimental]: `rtx:thing` leaves rt in 0.4 src/main.ts:2:21"]);
}

#[test]
fn list_prints_what_the_toolchain_has() {
    let project = project("experimental");
    project.write("toolchain/std/rtx/another/README.md", readme("removed in 0.4").as_bytes());
    let expected = "rtx:another  2026-12-22  removed in 0.4  Things to try.
rtx:thing    2026-12-22  experimental    Things to try.
";
    assert_eq!(project.rt("rtx list"), Ran::new(0, expected, ""));
    project.write("toolchain/std/rtx/another/README.md", b"# Nothing\n");
    let wrong = project.rt("rtx list");
    assert_eq!((wrong.code, wrong.out.lines().count()), (3, 1));
    assert_eq!(wrong.err, "error: the README.md of `rtx:another` does not start with `+++`\n");
    fs::remove_dir_all(project.0.join("toolchain/std/rtx")).expect("removed");
    assert_eq!(project.rt("rtx list"), Ran::new(0, "", "this toolchain has no experimental module\n"));
    assert_eq!((project.rt("rtx").code, project.rt("rtx add").code), (2, 2));
}

#[test]
fn the_page_of_a_module_has_every_field() {
    let right = readme("stable in 1.2");
    let module = parse("thing", &right).expect("a right page");
    assert_eq!((module.status, module.since), (Status::StableIn(Release(1, 2)), Release(0, 1)));
    let without = |from: &str, to: &str| parse("thing", &right.replacen(from, to, 1)).expect_err("a wrong page");
    assert_eq!(without("summary = \"Things to try.\"\n", ""), "has no `summary`");
    assert_eq!(without("try.", "try"), "has a `summary` that is not a sentence");
    assert_eq!(without("\"040\"", "\"40\""), "has a `specification` that is not the three digits of a specification");
    for day in ["2026-13-01", "2026-12-32", "22-12-2026", "today"] {
        let message = "has a `entered` that is not a day, as in \"2027-01-31\"";
        assert_eq!(without("2026-12-22", day), message, "{day}");
    }
    assert_eq!(without("\"0.1\"", "\"one\""), "has a `since` that is not a release, as in \"1.2\"");
    let form = "\"experimental\", \"stabilizing\", \"stable in 1.2\" or \"removed in 1.2\"";
    for status in ["stable", "stable in x", "removed", "new"] {
        assert_eq!(without("stable in 1.2", status), format!("has a `status` that is not {form}"), "{status}");
    }
    assert_eq!(without("- Its", "Its"), "has no section `## Stabilization criteria` with a list");
    assert_eq!(without("+++\n\n#", "\n\n#"), "has no second `+++`");
    assert!(!without("summary =", "summary").is_empty());
}
