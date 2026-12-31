//! How the calls of an island go to its actions: one after another, with what each one shows. `calls.mjs` has the server.

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::process::Command;

use rtc_client::{Client, Settings, Stub, Stubs, Wanted, write};
use rtc_types::WireForm;
use xtask::strict_suite::node_of_tests;

use crate::support::{checked, library_text};

const PAGE: &str = include_str!("calls.mjs");

const SERVER: &str = r#"import { action, type Ctx } from "rt:http";

export const save = action(async (_ctx: Ctx, text: string) => text);
"#;

const ISLAND: &str = r#"import { signal, useAction, useActionState, useOptimistic } from "rt:ui";
import { save } from "./b.server.ts";

/** How the call `name` ends. */
async function told(name: string, call: Promise<unknown>): Promise<string> {
  try {
    await call;
    return `${name} ends`;
  } catch (error) {
    return `${name} fails: ${error instanceof Error ? error.message : "?"}`;
  }
}

/** Lets run what waits for the end of a handler. */
function later(): Promise<void> {
  return new Promise<void>((done) => {
    setTimeout(done, 1);
  });
}

export async function refused(): Promise<string> {
  const [state, submit, pending] = useActionState(save, "", (before, text) => before + text);
  const first = submit("a!");
  const second = submit("b");
  const third = submit("c");
  const ends = [await told("a!", first)];
  // It does not wait for the ones that the refused one ends, and it is not one of them.
  const next = submit("d");
  ends.push(await told("b", second), await told("c", third));
  const last = submit("e");
  ends.push(`pending ${pending()}`, await told("d", next), await told("e", last));
  return [...ends, `state ${state()}, pending ${pending()}`].join("\n");
}

export async function shown(): Promise<string> {
  const [saved] = signal("saved");
  const [now, add] = useOptimistic(saved, (before, text: string) => `${before} ${text}`);
  const [send] = useAction(save);
  const seen: string[] = [];
  const see = (when: string): void => {
    seen.push(`${when}: ${now()}`);
  };
  add("alone");
  see("without a call");
  await later();
  see("later");
  const good = send("f");
  add("late");
  await later();
  see("during a call");
  await good;
  await later();
  see("after it");
  add("own");
  const bad = send("g!");
  await later();
  see("before it is refused");
  seen.push(await told("g!", bad));
  await later();
  see("after it is refused");
  return seen.join("\n");
}
"#;

struct Save;

impl Stubs for Save {
    fn stub(&self, _file: usize, name: &str) -> Option<Stub> {
        (name == "save").then(|| Stub {
            function: "action",
            url: "/_rt/fn/save".to_owned(),
            input: WireForm::Same,
            output: WireForm::Same,
        })
    }
}

fn made(name: &str, is_release: bool) -> Client {
    let checked = checked(&[("a.ts", ISLAND), ("b.server.ts", SERVER)]);
    let settings = Settings {
        is_release,
        library: &library_text,
        messages: &HashMap::new(),
        stubs: &Save,
        has_links: false,
        is_hot: false,
        first: &[],
        served: &|name, _| format!("{name}.js"),
    };
    write(&checked.program, &[Wanted { file: 0, export: name.to_owned(), props: None }], &settings)
}

/// What the page prints when it calls `name`, in the build `is_release`.
fn printed(name: &str, is_release: bool) -> Vec<String> {
    let made = made(name, is_release);
    assert_eq!(made.problems, []);
    let build = if is_release { "release" } else { "development" };
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("client-calls-{build}-{name}"));
    fs::create_dir_all(&folder).expect("a folder");
    fs::write(folder.join("package.json"), "{\"type\":\"module\"}").expect("the package");
    fs::write(folder.join("calls.mjs"), PAGE).expect("the page");
    for module in &made.modules {
        fs::write(folder.join(&module.name), &module.text).expect("a module");
    }
    let (module, exported) = made.wanted[0].as_ref().expect("the function");
    let node = node_of_tests(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).expect("Node.js");
    let ran = Command::new(node)
        .arg(folder.join("calls.mjs"))
        .args([&made.modules[*module].name, exported])
        .output()
        .expect("Node.js runs");
    assert!(ran.status.success(), "{}", String::from_utf8_lossy(&ran.stderr));
    String::from_utf8(ran.stdout).expect("a text").lines().map(str::to_owned).collect()
}

#[test]
fn a_submission_that_fails_ends_the_ones_that_wait_and_the_next_ones_go_in_order() {
    for is_release in [false, true] {
        assert_eq!(
            printed("refused", is_release),
            [
                "sent a!",
                "answered a!",
                "sent d",
                "answered d",
                "sent e",
                "answered e",
                "a! fails: no a!",
                "b fails: no a!",
                "c fails: no a!",
                "pending true",
                "d ends",
                "e ends",
                "state de, pending false",
            ]
        );
    }
}

#[test]
fn a_change_is_shown_until_its_action_ends() {
    for is_release in [false, true] {
        assert_eq!(
            printed("shown", is_release),
            [
                "sent f",
                "answered f",
                "sent g!",
                "answered g!",
                "without a call: saved alone",
                "later: saved",
                "during a call: saved late",
                "after it: saved",
                "before it is refused: saved own",
                "g! fails: no g!",
                "after it is refused: saved",
            ]
        );
    }
}
