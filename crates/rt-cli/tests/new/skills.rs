//! The steps of each skill for coding agents, followed in a project of `rt new`: a block with a path
//! is a file to write, and each line of a block `sh` is a command that must end well.

use std::collections::BTreeSet;

use rt_project::templates::SKILLS;

use crate::installed;
use crate::support::Project;

const APP: &str = "app";

/// A block of code of a skill.
#[derive(Default)]
struct Block {
    /// The word after the three quotes.
    kind: String,
    /// The path after it, for a file.
    path: String,
    text: String,
}

fn blocks(skill: &str) -> Vec<Block> {
    let mut found: Vec<Block> = Vec::new();
    let mut indent = None;
    for line in skill.lines() {
        let inner = line.trim_start();
        match (indent, inner.strip_prefix("```")) {
            (None, Some(info)) => {
                let (kind, path) = info.split_once(' ').unwrap_or((info, ""));
                found.push(Block { kind: kind.to_owned(), path: path.to_owned(), text: String::new() });
                indent = Some(line.len() - inner.len());
            }
            (Some(_), Some(_)) => indent = None,
            (Some(width), None) => {
                let block = found.last_mut().expect("an open block");
                block.text += line.get(width..).unwrap_or_default();
                block.text.push('\n');
            }
            (None, None) => {}
        }
    }
    found
}

fn project() -> Project {
    let project = installed(&[]);
    let ran = project.rt(&format!("new {APP} --no-git"));
    assert_eq!(ran.code, 0, "{}", ran.err);
    project
}

fn skill(name: &str) -> &'static str {
    let path = format!(".claude/skills/{name}/SKILL.md");
    SKILLS.iter().find(|(known, _)| *known == path).map(|(_, text)| *text).expect("the skill")
}

/// The file `path` that a skill writes.
fn skill_file(name: &str, path: &str) -> String {
    blocks(skill(name)).into_iter().find(|block| block.path == path).expect("a block with this path").text
}

/// Follows the steps of a skill in `project`.
fn follow(project: &Project, name: &str) {
    for Block { kind, path, text } in blocks(skill(name)) {
        if kind == "sh" {
            for line in text.lines() {
                let command = line.strip_prefix("rt ").expect("a command of rt");
                let ran = project.rt_in(APP, command);
                assert_eq!(ran.code, 0, "{name}: `{line}`\n{}{}", ran.out, ran.err);
            }
        } else {
            assert!(!path.is_empty(), "{name}: a block without the path of its file");
            project.write(&format!("{APP}/{path}"), text.as_bytes());
        }
    }
}

#[test]
fn a_skill_says_when_an_agent_uses_it() {
    for (path, text) in SKILLS {
        let name = path.split('/').rev().nth(1).expect("the folder of the skill");
        let start = format!("---\nname: {name}\ndescription: ");
        let rest = text.strip_prefix(&start).unwrap_or_else(|| panic!("{path} starts with `{start}`"));
        let (description, _) = rest.split_once("\n---\n").expect("the end of the description");
        assert!(description.contains("Use it when") && !description.contains('\n'), "{description}");
    }
}

#[test]
fn both_folders_of_the_agents_have_the_same_skills() {
    let of = |folder: &str| -> BTreeSet<(&str, &str)> {
        SKILLS.iter().filter_map(|(path, text)| Some((path.strip_prefix(folder)?, *text))).collect()
    };
    assert_eq!(of(".claude/skills/"), of(".agents/skills/"));
    assert_eq!(of(".claude/skills/").len() * 2, SKILLS.len());
}

#[test]
fn a_route_is_added() {
    follow(&project(), "rt-add-route");
}

#[test]
fn a_server_function_is_added() {
    follow(&project(), "rt-add-server-function");
}

#[test]
fn an_island_is_added() {
    let project = project();
    follow(&project, "rt-add-island");
    // Its conventions say what happens outside an island.
    let outside = skill_file("rt-add-island", "src/components/Quantity.tsx").replace("island(Stepper)", "Stepper");
    project.write("app/src/components/Quantity.tsx", outside.as_bytes());
    let ran = project.rt_in(APP, "check");
    let shown = ran.out + &ran.err;
    assert!(ran.code == 1 && shown.contains("ui::client-only"), "{shown}");
}

#[test]
fn a_migration_is_added() {
    follow(&project(), "rt-add-migration");
}

#[test]
fn a_module_is_added() {
    follow(&project(), "rt-add-module");
}

#[test]
fn the_diagnostics_are_fixed() {
    let project = project();
    let text = "var total: any = 1;\nif (total == 2) throw \"two\";\nexport default {\n  fetch(_request: Request): Response {\n    return new Response(\"ok\");\n  },\n};\n";
    project.write("app/src/main.ts", text.as_bytes());
    assert_eq!(project.rt_in(APP, "check src").code, 1);
    follow(&project, "rt-fix-diagnostics");
}
