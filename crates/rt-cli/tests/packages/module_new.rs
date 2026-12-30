//! `rt module new` (059 story 6, SC-006): the files that it writes, and that they have nothing wrong.

use std::os::unix::fs::symlink;
use std::path::Path;

use crate::support::{MANIFEST, Project, Ran};
use crate::toolchain::install;

fn read(project: &Project, path: &str) -> String {
    std::fs::read_to_string(project.0.join(path)).expect(path)
}

/// Checks a module of a workspace with its tests, by the library of the repository.
fn nothing_wrong(project: &Project, workspace: &str, folder: &str) {
    install(project);
    let library = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../std");
    symlink(library, project.0.join("toolchain/std")).expect("the library");
    let ran = project.rt_in(workspace, &format!("check {folder}"));
    assert_eq!(ran.code, 0, "{}", ran.err);
    let ran = project.rt_in(workspace, &format!("lint {folder} --deny-warnings"));
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert_eq!(project.rt_in(workspace, &format!("fmt --check {folder}")).code, 0);
    let ran = project.rt_in(workspace, "check --boundaries");
    assert_eq!(ran.code, 0, "{}", ran.err);
}

#[test]
fn a_module_in_layers_is_a_member_with_nothing_wrong() {
    let project = Project::new(&[("rt.toml", "[workspace]\nmembers = [\"modules/*\"]\n")]);
    let ran = project.rt("module new @shop/payments");
    let said = "created `@shop/payments` in `modules/payments` with the template `hexagonal`\n";
    assert_eq!(ran, Ran::new(0, "", said));
    assert!(read(&project, "modules/payments/rt.toml").starts_with("[package]\nname = \"@shop/payments\"\n"));
    assert_eq!(read(&project, "rt.toml"), "[workspace]\nmembers = [\"modules/*\"]\n");
    nothing_wrong(&project, ".", "modules/payments");
    let path = "modules/payments/src/domain/item.ts";
    let text = read(&project, path);
    project.write(path, format!("import \"../infrastructure/memory-item-store\";\n{text}").as_bytes());
    let ran = project.rt("check --boundaries");
    assert!(ran.err.contains("error[module::boundary]: `domain` may not import `infrastructure`"), "{}", ran.err);
}

#[test]
fn a_project_becomes_a_workspace_with_its_first_module() {
    let project = Project::new(&[("keep", "")]);
    assert_eq!(project.rt("new shop --no-git").code, 0);
    let ran = project.rt_in("shop/src", "module new prices --template plain --into packages");
    assert_eq!(ran, Ran::new(0, "", "created `prices` in `packages/prices` with the template `plain`\n"));
    assert!(read(&project, "shop/rt.toml").ends_with("\n[workspace]\nmembers = [\"packages/*\"]\n"));
    nothing_wrong(&project, "shop", "packages/prices");
    let config = read(&project, "shop/tsconfig.json");
    assert!(config.contains("\"tests\", \"packages/prices/src\", \"packages/prices/tests\"]"), "{config}");
    assert!(config.contains("      \"prices/testing\": [\"./packages/prices/src/testing.ts\"]\n    }"), "{config}");
    let main = "import { greet } from \"prices\";\nconsole.log(greet(\"Ada\"));\n";
    project.write("shop/src/main.ts", main.as_bytes());
    assert_eq!(project.rt_in("shop", "add prices").code, 0);
    assert_eq!(project.rt_in("shop", "check src"), Ran::new(0, "", "checked 3 modules: no errors\n"));
}

#[test]
fn what_cannot_be_a_module_is_refused() {
    let project = Project::new(&[("rt.toml", MANIFEST), ("modules/old/file", "")]);
    let first = |line: &str| {
        let ran = project.rt(line);
        (ran.code, ran.err.lines().next().unwrap_or_default().to_owned())
    };
    assert_eq!(first("module").0, 2);
    assert_eq!(
        first("module old x"),
        (2, "error: `rt module` has no action `old`: use `rt module new <name>`".to_owned())
    );
    assert_eq!(first("module new Old").0, 2);
    assert_eq!(first("module new x --into ../y"), (2, "error: `--into` is a folder inside the workspace".to_owned()));
    assert_eq!(first("module new x --template round").0, 2);
    assert_eq!(first("module new old"), (78, "error: the folder `modules/old` is not empty".to_owned()));
    assert_eq!(first("module new app"), (78, "error: the workspace has a package `app` already".to_owned()));
    assert_eq!(read(&project, "rt.toml"), MANIFEST);
}
