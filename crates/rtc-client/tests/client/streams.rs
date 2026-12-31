//! What an island shows of a stream of the server while the connection goes and comes. `streams.mjs` has the server.

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::process::Command;

use rtc_client::{Settings, Stub, Stubs, Wanted, write};
use rtc_types::WireForm;
use xtask::strict_suite::node_of_tests;

use crate::support::{checked, library_text};

const PAGE: &str = include_str!("streams.mjs");
const DOM: &str = include_str!("page.mjs");

const SERVER: &str = r#"import { type Ctx, stream } from "rt:http";

export const ticks = stream(async function* (_ctx: Ctx, input: string): AsyncGenerator<string | undefined> {
  yield input;
});
"#;

const ISLAND: &str = r#"import { ErrorBoundary, type JSX, useStream } from "rt:ui";
import { ticks } from "./b.server.ts";

function Ticks(): JSX.Element {
  const all = useStream(ticks, () => "a");
  return <p>{all().map((one) => one ?? "nothing").join(" ")}</p>;
}

export function Part(): JSX.Element {
  return <ErrorBoundary fallback={(error) => <b>{error.message}</b>}><Ticks /></ErrorBoundary>;
}
"#;

/// The stream `ticks`, whose values go as they are.
struct Ticks;

impl Stubs for Ticks {
    fn stub(&self, _file: usize, name: &str) -> Option<Stub> {
        (name == "ticks").then(|| Stub {
            function: "stream",
            url: "/_rt/fn/x".to_owned(),
            input: WireForm::default(),
            output: WireForm::default(),
        })
    }
}

/// What the page of the island prints in both builds, which is the same.
fn printed(name: &str, steps: &[&str]) -> Vec<String> {
    let run = |is_release: bool| {
        let checked = checked(&[("main.tsx", ISLAND), ("b.server.ts", SERVER)]);
        let named = |name: &str, _: &[u8]| format!("{name}.js");
        let settings = Settings {
            is_release,
            is_hot: false,
            library: &library_text,
            messages: &HashMap::new(),
            stubs: &Ticks,
            has_links: false,
            first: &[],
            served: &named,
        };
        let wanted = Wanted { file: 0, export: "Part".to_owned(), props: None };
        let made = write(&checked.program, &[wanted], &settings);
        assert_eq!(made.problems, []);
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("client-streams-{name}-{is_release}"));
        fs::create_dir_all(&folder).expect("a folder");
        fs::write(folder.join("package.json"), "{\"type\":\"module\"}").expect("the package");
        fs::write(folder.join("streams.mjs"), PAGE).expect("the page");
        fs::write(folder.join("page.mjs"), DOM).expect("its elements");
        for module in &made.modules {
            fs::write(folder.join(&module.name), &module.text).expect("a module");
        }
        let (_, island) = made.wanted[0].as_ref().expect("the island");
        let node = node_of_tests(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).expect("Node.js");
        let ran =
            Command::new(node).arg(folder.join("streams.mjs")).arg(island).args(steps).output().expect("Node.js runs");
        assert!(ran.status.success(), "{}", String::from_utf8_lossy(&ran.stderr));
        String::from_utf8(ran.stdout).expect("a text").lines().map(str::to_owned).collect::<Vec<_>>()
    };
    let development = run(false);
    assert_eq!(run(true), development);
    development
}

const FIRST: &str = "connection 1 to /_rt/fn/x?i=%22a%22";

#[test]
fn a_stream_gives_its_values_and_one_that_is_undefined() {
    let steps = ["value \"one\"", "value ", "lost", "value \"two\"", "end"];
    let expected = [FIRST, "one", "one nothing", "one nothing", "one nothing two", "one nothing two"];
    assert_eq!(printed("values", &steps), expected);
}

#[test]
fn a_stream_connects_again_when_the_server_comes_back() {
    let steps = ["value \"one\"", "refused 503", "refused 200", "value \"two\""];
    let again = |count: usize| format!("connection {count} to /_rt/fn/x?i=%22a%22");
    let (second, third) = (again(2), again(3));
    assert_eq!(printed("back", &steps), [FIRST, "one", &second, "one", &third, "one", "one two"]);
}

#[test]
fn a_page_of_another_version_loads_again_and_a_refusal_is_an_error_of_the_island() {
    assert_eq!(printed("version", &["refused 409 x-rt-reload"]), [FIRST, "the page loads again", ""]);
    assert_eq!(printed("refused", &["refused 400"]), [FIRST, "no stream, 400"]);
}
