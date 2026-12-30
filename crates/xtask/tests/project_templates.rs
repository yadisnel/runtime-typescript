//! The `rt new` templates against their contracts (003 T003, T004, FR-001, FR-025): every option of the table of
//! `specs/003-strict-language/contracts/project-config.md` has its required value in `tsconfig.json`, and every
//! declaration of `contracts/api-rt-env.md` is in `rt-env.d.ts`. The tests read the contracts, so a change of either
//! side alone fails.

use std::path::PathBuf;

use xtask::json::{self, Value};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> String {
    std::fs::read_to_string(repo().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The rows of the contract table: the option path and the required value cell.
fn required_options() -> Vec<(String, String)> {
    read("specs/003-strict-language/contracts/project-config.md")
        .lines()
        .filter_map(|line| {
            let cells: Vec<&str> = line.split(" | ").collect();
            let option = cells.first()?.trim_start_matches("| ").strip_prefix('`')?.strip_suffix('`')?;
            Some((option.to_owned(), cells.get(1)?.trim().to_owned()))
        })
        .collect()
}

/// The value at the dotted `path` of `value`.
fn at<'a>(value: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.').try_fold(value, |v, key| v.get(key))
}

#[test]
fn tsconfig_has_every_required_value() {
    let tsconfig = json::parse(&read("crates/rt-project/templates/new/tsconfig.json")).expect("tsconfig.json is JSON");
    let rows = required_options();
    assert_eq!(rows.len(), 17, "the contract has 17 options: {rows:?}");
    for (option, required) in rows {
        let actual = at(&tsconfig, &option);
        if required == "absent or `false`" {
            assert!(matches!(actual, None | Some(Value::Bool(false))), "{option} must be absent or false: {actual:?}");
            continue;
        }
        let text = required.trim_matches('`').replace("\\|", "|");
        let expected = json::parse(&text).unwrap_or_else(|e| panic!("{option}: `{text}` is not JSON: {e}"));
        assert_eq!(actual, Some(&expected), "{option}");
    }
}

#[test]
fn rt_env_declares_every_name_of_its_contract() {
    let contract = read("specs/003-strict-language/contracts/api-rt-env.md");
    let template = read("crates/rt-project/templates/new/rt-env.d.ts");
    let normalize = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let template = normalize(&template);
    let blocks: Vec<&str> = contract.split("```ts\n").skip(1).filter_map(|rest| rest.split("```").next()).collect();
    assert_eq!(blocks.len(), 11, "the contract declares seven numeric types, Ctx, comptime, RtEnv and ImportMeta");
    for block in blocks {
        assert!(template.contains(&normalize(block)), "rt-env.d.ts lacks `{}`", block.trim());
    }
}
