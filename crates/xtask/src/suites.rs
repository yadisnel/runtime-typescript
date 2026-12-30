//! `strict-suite` and `bench-reference`: each runs its suite, and passes with "no suite" where its folder is not.

use std::path::Path;

use crate::gates::Step;

/// A suite gate: its command name, the folder that means the suite exists, and the command that runs it.
#[derive(Debug, Clone, Copy)]
pub struct Suite {
    /// Name of the `cargo xtask` command.
    pub name: &'static str,
    /// Folder of the suite.
    pub folder: &'static str,
}

/// The suites, in the order in which they run.
pub const SUITES: &[Suite] = &[
    Suite { name: "strict-suite", folder: "crates/rtc-tests/strict" },
    Suite { name: "bench-reference", folder: "bench/scenarios/reference" },
];

/// What a suite gate does on this tree.
#[derive(Debug, PartialEq, Eq)]
pub enum Plan {
    /// There is no suite; the gate passes with this message.
    NoSuite(String),
    /// The suite exists; these steps run it.
    Run(Vec<Step>),
}

/// The plan of the suite called `name`, or `None` for an unknown name.
#[must_use]
pub fn plan(root: &Path, name: &str) -> Option<Plan> {
    let suite = SUITES.iter().find(|suite| suite.name == name)?;
    if !root.join(suite.folder).is_dir() {
        return Some(Plan::NoSuite(format!("{}: no suite, which goes in `{}`", suite.name, suite.folder)));
    }
    let runner = match suite.name {
        "bench-reference" => Step::new("bash", &["bench/run.sh", "reference"], root),
        other => Step::new("cargo", &["run", "--quiet", "--package", "rtc-tests", "--bin", other], root),
    };
    Some(Plan::Run(vec![runner]))
}

#[cfg(test)]
mod tests {
    use super::{Plan, SUITES, plan};

    #[test]
    fn absent_folders_mean_no_suite_and_present_ones_run() {
        let root = std::env::temp_dir().join(format!("rt-suites-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for suite in SUITES {
            let message = format!("{}: no suite, which goes in `{}`", suite.name, suite.folder);
            assert_eq!(plan(&root, suite.name), Some(Plan::NoSuite(message)));
            std::fs::create_dir_all(root.join(suite.folder)).expect("dir");
            assert_eq!(plan(&root, suite.name).map(|p| matches!(p, Plan::Run(_))), Some(true));
        }
        assert_eq!(plan(&root, "nope"), None);
        std::fs::remove_dir_all(root).expect("cleanup");
    }
}
