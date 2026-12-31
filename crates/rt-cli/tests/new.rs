//! `rt new`, `rt init` and `rt agents update`: the files they write and what they leave alone.

#[path = "new/migrate.rs"]
mod migrate;
#[path = "new/skills.rs"]
mod skills;
mod support;

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use rt_project::templates::{ALL, SKILLS};
use support::{Project, Ran};

/// The files of the template `minimal`, with the skills.
const FILES: [&str; 23] = [
    ".agents/skills/rt-add-island/SKILL.md",
    ".agents/skills/rt-add-migration/SKILL.md",
    ".agents/skills/rt-add-module/SKILL.md",
    ".agents/skills/rt-add-route/SKILL.md",
    ".agents/skills/rt-add-server-function/SKILL.md",
    ".agents/skills/rt-fix-diagnostics/SKILL.md",
    ".claude/skills/rt-add-island/SKILL.md",
    ".claude/skills/rt-add-migration/SKILL.md",
    ".claude/skills/rt-add-module/SKILL.md",
    ".claude/skills/rt-add-route/SKILL.md",
    ".claude/skills/rt-add-server-function/SKILL.md",
    ".claude/skills/rt-fix-diagnostics/SKILL.md",
    ".gitignore",
    ".mcp.json",
    "AGENTS.md",
    "CLAUDE.md",
    "Dockerfile",
    "README.md",
    "rt-env.d.ts",
    "rt.toml",
    "src/main.ts",
    "tests/main.test.ts",
    "tsconfig.json",
];

/// A folder with these files, and with a toolchain that has the standard library of the repository.
fn installed(files: &[(&str, &str)]) -> Project {
    let project = Project::new(files);
    fs::create_dir_all(project.0.join("toolchain/bin")).expect("the folder");
    fs::copy(env!("CARGO_BIN_EXE_rt"), project.0.join("toolchain/bin/rt")).expect("the program");
    let library = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../std");
    symlink(library, project.0.join("toolchain/std")).expect("the library");
    project
}

/// The files of a folder, by their path in it, without those of git.
fn files(folder: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut pending = vec![folder.to_path_buf()];
    while let Some(next) = pending.pop() {
        for entry in fs::read_dir(next).expect("a folder").flatten() {
            let path = entry.path();
            if path.is_dir() {
                if entry.file_name() != ".git" {
                    pending.push(path);
                }
            } else {
                found.push(path.strip_prefix(folder).expect("inside").to_str().expect("UTF-8").to_owned());
            }
        }
    }
    found.sort();
    found
}

fn read(project: &Project, path: &str) -> String {
    fs::read_to_string(project.0.join(path)).expect("the file")
}

#[test]
fn new_writes_a_project_that_checks() {
    let project = installed(&[("keep", "")]);
    let ran = project.rt("new shop");
    assert_eq!((ran.code, ran.out.as_str()), (0, ""), "{}", ran.err);
    assert_eq!(ran.err, "created `shop` with the template `minimal`\n\nTo check it:\n\n  cd shop\n  rt check\n");
    assert_eq!(files(&project.0.join("shop")), FILES);
    assert!(project.0.join("shop/.git").is_dir());
    assert!(read(&project, "shop/rt.toml").starts_with("[package]\nname = \"shop\"\nversion = \"0.1.0\"\n"));
    assert!(read(&project, "shop/README.md").starts_with("# shop\n"));
    assert!(
        read(&project, "shop/Dockerfile").ends_with("\nFROM scratch\nCOPY dist/shop /app\nENTRYPOINT [\"/app\"]\n")
    );
    assert_eq!(project.rt_in("shop", "check src"), Ran::new(0, "", "checked 1 module: no errors\n"));
    assert_eq!(project.rt_in("shop", "fmt --check"), Ran::new(0, "", "2 files are formatted\n"));
    assert_eq!(project.rt_in("shop", "lint src --deny-warnings"), Ran::new(0, "", "linted 1 module: nothing found\n"));
}

#[test]
fn each_template_has_nothing_wrong() {
    let project = installed(&[("keep", "")]);
    for template in ALL.map(|template| template.name) {
        assert_eq!(project.rt(&format!("new {template} --no-git --template {template}")).code, 0);
        for line in ["check --deny-warnings", "fmt --check", "lint --deny-warnings"] {
            let ran = project.rt_in(template, line);
            assert_eq!((ran.code, ran.out.as_str()), (0, ""), "{template}: rt {line}: {}", ran.err);
        }
    }
    assert!(read(&project, "api/src/config.ts").contains("\"api.db\""));
    assert!(read(&project, "fullstack/src/routes/_layout.tsx").contains("\nconst NAME = \"fullstack\";\n"));
    assert!(!project.0.join("fullstack/src/routes/index.ts").exists());
    // The name of the project changes the length of the lines that have it.
    let long = "a-shop-that-sells-tea-and-coffee-and-the-cups-to-drink-them";
    for template in ["api", "fullstack"] {
        assert_eq!(project.rt(&format!("new long/{template}/{long} --no-git --template {template}")).code, 0);
        assert_eq!(project.rt_in(&format!("long/{template}/{long}"), "fmt --check").code, 0);
    }
}

#[test]
fn new_takes_a_path_and_no_repository() {
    let project = Project::new(&[("apps/empty/keep", "")]);
    fs::remove_file(project.0.join("apps/empty/keep")).expect("removed");
    assert_eq!(project.rt("new apps/empty --no-git --quiet"), Ran::new(0, "", ""));
    assert!(!project.0.join("apps/empty/.git").exists());
    assert!(read(&project, "apps/empty/rt.toml").contains("name = \"empty\""));
    assert_eq!(project.rt("-C apps new other --no-git").code, 0);
    assert!(project.0.join("apps/other/rt.toml").is_file());
}

#[test]
fn new_takes_a_name_with_its_scope() {
    let project = Project::new(&[("keep", "")]);
    assert_eq!(project.rt("new @acme/tool --no-git --quiet"), Ran::new(0, "", ""));
    assert!(read(&project, "@acme/tool/rt.toml").contains("name = \"@acme/tool\""));
    assert!(read(&project, "@acme/tool/Dockerfile").contains("COPY dist/tool /app"));
}

#[test]
fn new_inside_a_repository_does_not_make_another() {
    let project = Project::new(&[(".git/HEAD", "ref: refs/heads/main\n")]);
    assert_eq!(project.rt("new shop").code, 0);
    assert!(!project.0.join("shop/.git").exists());
}

#[test]
fn new_refuses_what_it_cannot_make() {
    let project = Project::new(&[("full/file", ""), ("file", "")]);
    let usage = |line: &str| {
        let ran = project.rt(line);
        assert_eq!((ran.code, ran.out.as_str()), (2, ""), "{}", ran.err);
        assert!(ran.err.ends_with("\n\nSee `rt help new`.\n"), "{}", ran.err);
        ran.err.lines().next().expect("a message").to_owned()
    };
    assert_eq!(usage("new"), "error: `rt new` needs the name of the project");
    assert_eq!(usage("new full"), "error: the folder `full` is not empty");
    assert_eq!(usage("new file"), "error: `file` is a file");
    let name = "a name has lowercase letters, digits and hyphens, and starts with a letter";
    assert_eq!(usage("new My_App"), format!("error: `My_App` cannot name a package; {name}"));
    assert_eq!(usage("new .."), format!("error: `..` cannot name a package; {name}"));
    assert_eq!(usage("new shop --template big"), "error: `--template` is one of minimal, api, fullstack, not `big`");
    assert_eq!(files(&project.0), ["file", "full/file"]);
}

#[test]
fn new_writes_the_registry_it_is_given() {
    let project = installed(&[("keep", "")]);
    assert_eq!(project.rt("new shop --no-git --registry https://packages.example").code, 0);
    assert!(read(&project, "shop/rt.toml").ends_with("\n[registries]\ndefault = \"https://packages.example\"\n"));
    assert_eq!(project.rt_in("shop", "check src").code, 0);
    assert_eq!(project.rt("new other --registry a\"b").code, 2);
}

#[test]
fn init_adds_what_is_missing_and_overwrites_nothing() {
    let project = Project::new(&[("My Shop/src/main.ts", "export {};\n"), ("My Shop/README.md", "mine\n")]);
    let ran = project.rt_in("My Shop", "init");
    let added: Vec<&str> =
        FILES.into_iter().filter(|f| !["src/main.ts", "tests/main.test.ts", "README.md"].contains(f)).collect();
    let listed: Vec<&str> = ran.err.lines().map(|line| line.strip_prefix("added ").expect("a file")).collect();
    let mut sorted = listed.clone();
    sorted.sort_unstable();
    assert_eq!((ran.code, sorted), (0, added));
    assert_eq!(read(&project, "My Shop/README.md"), "mine\n");
    assert!(read(&project, "My Shop/rt.toml").contains("name = \"my-shop\""));
    assert_eq!(project.rt_in("My Shop", "check src").code, 0);
    assert_eq!(project.rt_in("My Shop", "init"), Ran::new(0, "", "nothing to add: every file is there\n"));
}

#[test]
fn agents_update_keeps_what_the_developer_wrote() {
    let project = Project::new(&[("keep", "")]);
    project.rt("new shop --no-git");
    let update = || project.rt_in("shop", "agents update");
    assert_eq!(update(), Ran::new(0, "", "nothing to update\n"));
    let whole = read(&project, "shop/AGENTS.md");
    let old = whole.replace("rt check", "rt old");
    project.write("shop/AGENTS.md", format!("Mine above.\n\n{old}\nMine below.\n").as_bytes());
    project.write("shop/CLAUDE.md", b"Only mine.\n");
    let skill = ".claude/skills/rt-add-route/SKILL.md";
    let text = read(&project, &format!("shop/{skill}"));
    project.write(&format!("shop/{skill}"), b"old\n");
    let servers = "{\n  // mine\n  \"mcpServers\": { \"db\": { \"command\": \"db\" } }\n}\n";
    project.write("shop/.mcp.json", servers.as_bytes());
    assert_eq!(
        update(),
        Ran::new(
            0,
            "",
            "updated AGENTS.md\nupdated CLAUDE.md\nupdated .mcp.json\nupdated .claude/skills/rt-add-route/SKILL.md\n"
        )
    );
    assert_eq!(read(&project, &format!("shop/{skill}")), text);
    assert_eq!(read(&project, "shop/AGENTS.md"), format!("Mine above.\n\n{whole}\nMine below.\n"));
    let claude = read(&project, "shop/CLAUDE.md");
    assert!(
        claude.starts_with("Only mine.\n\n<!-- rt:agents:start -->\n") && claude.contains("@AGENTS.md"),
        "{claude}"
    );
    let config = read(&project, "shop/.mcp.json");
    let entry = "{ \"command\": \"rt\", \"args\": [\"mcp\"] }";
    assert_eq!(config, servers.replace("{ \"db\"", &format!("{{ \"rt\": {entry}, \"db\"")));
    assert_eq!(update().err, "nothing to update\n");
}

#[test]
fn agents_update_writes_the_entry_of_the_server_in_any_configuration() {
    let project = Project::app(&[("AGENTS.md", ""), ("CLAUDE.md", "")]);
    let entry = "{ \"command\": \"rt\", \"args\": [\"mcp\"] }";
    let after = |given: &str| {
        project.write(".mcp.json", given.as_bytes());
        let ran = project.rt("agents update");
        assert_eq!(ran.code, 0, "{}", ran.err);
        read(&project, ".mcp.json")
    };
    assert_eq!(after("{}"), format!("{{ \"mcpServers\": {{ \"rt\": {entry} }} }}"));
    assert_eq!(after("{ \"mcpServers\": {} }"), format!("{{ \"mcpServers\": {{ \"rt\": {entry} }} }}"));
    assert_eq!(after("{ \"a\": 1 }"), format!("{{ \"mcpServers\": {{ \"rt\": {entry} }}, \"a\": 1 }}"));
    let old = "{ \"mcpServers\": { \"rt\": { \"command\": \"old\" } } }";
    assert_eq!(after(old), format!("{{ \"mcpServers\": {{ \"rt\": {entry} }} }}"));
}

#[test]
fn agents_update_says_what_it_cannot_read() {
    let project = Project::app(&[("AGENTS.md", "<!-- rt:agents:start -->\nno end\n"), (".mcp.json", "[1]")]);
    let ran = project.rt("agents update");
    let block = "error: `AGENTS.md` has `<!-- rt:agents:start -->` without `<!-- rt:agents:end -->` after it\n";
    let config = "error: `.mcp.json` is not an object with the servers in `mcpServers`\n";
    let skills: String = SKILLS.iter().flat_map(|(path, _)| ["updated ", path, "\n"]).collect();
    assert_eq!(ran, Ran::new(1, "", &format!("updated CLAUDE.md\n{skills}{block}{config}")));
    assert_eq!(read(&project, "AGENTS.md"), "<!-- rt:agents:start -->\nno end\n");
    assert_eq!(project.rt("agents").code, 2);
    assert_eq!(project.rt("agents refresh").code, 2);
}
