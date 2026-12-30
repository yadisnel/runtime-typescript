//! The solutions of the tasks for coding agents (070 FR-004), each in its project as `cargo xtask agent-eval` leaves it: the
//! checker, the linter and the security rules accept them. Their tests run on Linux, with `agent-eval --solutions`.

use std::fs;
use std::path::Path;

use crate::installed;
use crate::support::Project;

/// Copies the files of a folder of a task over its project.
fn put(from: &Path, project: &Project, to: &str) {
    for entry in fs::read_dir(from).into_iter().flatten().flatten() {
        let path = entry.path();
        let place = format!("{to}/{}", entry.file_name().to_string_lossy());
        if path.is_dir() {
            put(&path, project, &place);
        } else {
            project.write(&place, &fs::read(&path).expect("a file"));
        }
    }
}

#[test]
fn the_solution_of_each_task_is_a_right_program() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let tasks = xtask::agent_eval::tasks(&root, "").expect("the corpus");
    let project = installed(&[]);
    let mut wrong = Vec::new();
    for task in &tasks {
        let ran = project.rt(&format!("new {} --no-git", task.id));
        assert_eq!(ran.code, 0, "{}", ran.err);
        for file in &task.without {
            fs::remove_file(project.0.join(&task.id).join(file)).expect("a file of a new project");
        }
        for part in ["start", "hidden", "solution"] {
            put(&root.join(xtask::agent_eval::TASKS).join(&task.id).join(part), &project, &task.id);
        }
        for command in task.commands.iter().filter(|command| *command != "rt test") {
            let ran = project.rt_in(&task.id, command.trim_start_matches("rt "));
            if ran.code != 0 {
                wrong.push(format!("{}: `{command}`\n{}{}", task.id, ran.out, ran.err));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
