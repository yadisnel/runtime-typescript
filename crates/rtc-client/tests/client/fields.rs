//! What a person puts in the fields of an island before its code is there. `fields.mjs` has the page.

use std::fs;
use std::path::Path;
use std::process::Command;

use crate::support::client;
use xtask::strict_suite::node_of_tests;

const PAGE: &str = include_str!("fields.mjs");
const DOM: &str = include_str!("page.mjs");

const ISLAND: &str = r#"import { type JSX, signal } from "rt:ui";

/** The text of the field that `event` comes from. */
function textOf(event: Event): string {
  const field: unknown = event.target;
  const hasText = typeof field === "object" && field !== null && "value" in field;
  return hasText && typeof field.value === "string" ? field.value : "";
}

/** Whether the field that `event` comes from is ticked. */
function isTicked(event: Event): boolean {
  const field: unknown = event.target;
  return typeof field === "object" && field !== null && "checked" in field && field.checked === true;
}

export function Form(): JSX.Element {
  const [name, setName] = signal("ann");
  const [isOn, setOn] = signal(false);
  const [note, setNote] = signal("one");
  const [size, setSize] = signal("m");
  const [color, setColor] = signal("red");
  return (
    <form title={`${name()} ${isOn()} ${note()} ${size()} ${color()}`}>
      <input value={name()} onInput={(event) => setName(textOf(event))} />
      <input type="checkbox" checked={isOn()} onChange={(event) => setOn(isTicked(event))} />
      <textarea onInput={(event) => setNote(textOf(event))}>{note()}</textarea>
      <select onChange={(event) => setSize(textOf(event))}>
        <option value="s" selected={size() === "s"}>S</option>
        <option value="m" selected={size() === "m"}>M</option>
      </select>
      <input type="radio" checked={color() === "red"} onChange={() => setColor("red")} />
      <input type="radio" checked={color() === "blue"} onChange={() => setColor("blue")} />
      <input value="fixed" />
    </form>
  );
}
"#;

/// What the page prints once the island is ready, in the build `is_release`, with the fields as `change` says.
fn printed(is_release: bool, change: &str) -> Vec<String> {
    let made = client(&[("main.tsx", ISLAND)], &["Form"], is_release);
    assert_eq!(made.problems, []);
    let build = if is_release { "release" } else { "development" };
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("client-fields-{build}-{change}"));
    fs::create_dir_all(&folder).expect("a folder");
    fs::write(folder.join("package.json"), "{\"type\":\"module\"}").expect("the package");
    fs::write(folder.join("fields.mjs"), PAGE).expect("the page");
    fs::write(folder.join("page.mjs"), DOM).expect("its elements");
    for module in &made.modules {
        fs::write(folder.join(&module.name), &module.text).expect("a module");
    }
    let (_, name) = made.wanted[0].as_ref().expect("the island");
    let node = node_of_tests(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).expect("Node.js");
    let ran = Command::new(node).arg(folder.join("fields.mjs")).args([name, change]).output().expect("Node.js runs");
    assert!(ran.status.success(), "{}", String::from_utf8_lossy(&ran.stderr));
    String::from_utf8(ran.stdout).expect("a text").lines().map(str::to_owned).collect()
}

#[test]
fn a_field_keeps_what_a_person_puts_before_its_island_is_ready() {
    for is_release in [false, true] {
        assert_eq!(
            printed(is_release, "changed"),
            [
                "ready page: typed true two s blue other",
                "ready island: typed true two s blue",
                "events: input 0, change 0, input 1, change 1, input 2, change 2, input 3, change 3, input 5, change 5, \
                 input 6, change 6",
                "later page: later true two s blue other",
                "later island: later true two s blue",
                "same fields: true",
            ]
        );
    }
}

#[test]
fn a_field_that_nobody_touched_has_no_event() {
    for is_release in [false, true] {
        assert_eq!(
            printed(is_release, "untouched"),
            [
                "ready page: ann false one m red fixed",
                "ready island: ann false one m red",
                "events: ",
                "later page: later false one m red fixed",
                "later island: later false one m red",
                "same fields: true",
            ]
        );
    }
}
