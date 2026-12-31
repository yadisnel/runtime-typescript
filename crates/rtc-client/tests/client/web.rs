//! The web classes in an island are those of the browser, however the program names them.

use rtc_client::{Client, NoStubs, Settings, Wanted, write};
use std::collections::HashMap;

use crate::support::{checked, client, library_text, text};

/// Globals that nobody imports, and classes imported by their name, by another one and as a namespace.
const ISLAND: &str = r#"import { EventSource } from "rt:sse";
import * as sockets from "rt:ws";
import { WebSocket as Socket } from "rt:ws";

export function f(): string {
  const address = new URL("https://example.org/a?b=1");
  const search = new URLSearchParams(address.search);
  const bytes = new TextEncoder().encode(btoa("a"));
  const stop = new AbortController();
  const given = new Headers({ a: "b" });
  const page = (): Promise<Response> => fetch(new Request(address, { signal: stop.signal }));
  const socket = (): Socket => new Socket("wss://example.org/1");
  const other = (): Socket => new sockets.WebSocket("wss://example.org/2");
  const events = (): EventSource => new EventSource("/events");
  const all = [typeof page, typeof socket, typeof other, typeof events].join(" ");
  return `${search.get("b")} ${bytes.length} ${given.get("a")} ${all}`;
}
"#;

/// The JavaScript of `f`, and the modules of the program that the browser gets.
fn made(is_release: bool) -> (Client, Vec<String>) {
    let checked = checked(&[("main.ts", ISLAND)]);
    let settings = Settings {
        is_release,
        is_hot: false,
        library: &library_text,
        messages: &HashMap::new(),
        stubs: &NoStubs,
        has_links: false,
        first: &[],
        served: &|name, _| format!("{name}.js"),
    };
    let client = write(&checked.program, &[Wanted { file: 0, export: "f".to_owned(), props: None }], &settings);
    let name = |file: &usize| checked.program.module(*file).map_or_else(String::new, |module| module.name.clone());
    let files = client.live.files.iter().map(name).collect();
    (client, files)
}

#[test]
fn an_island_has_the_web_classes_of_the_browser_and_none_of_rt() {
    for is_release in [false, true] {
        let (client, files) = made(is_release);
        assert_eq!(client.problems, []);
        assert_eq!(files, ["main.ts"], "the code of the server stays there");
        let shown = text(&client, "main.js");
        for class in ["URL", "URLSearchParams", "TextEncoder", "AbortController", "Headers", "Request", "EventSource"] {
            assert!(shown.contains(&format!("new {class}")), "{class} in {shown}");
        }
        for address in ["/1", "/2"] {
            assert!(shown.contains(&format!("new WebSocket(\"wss://example.org{address}\")")), "{shown}");
        }
        assert!(shown.contains("btoa(") && shown.contains("fetch("), "{shown}");
        for module in &client.modules {
            for class in ["class URL", "class Headers", "class TextEncoder", "class AbortController"] {
                assert!(!module.text.contains(class), "{class} in {}", module.name);
            }
        }
    }
}

#[test]
fn a_name_of_the_program_does_not_hide_the_class_of_the_browser() {
    let code = "import { WebSocket as Socket } from \"rt:ws\";\n\
        export function f(): Socket {\n  const WebSocket = \"wss://example.org/\";\n  \
        return new Socket(WebSocket);\n}\n";
    let client = client(&[("main.ts", code)], &["f"], false);
    let shown = text(&client, "main.js");
    assert!(shown.contains("return new WebSocket(WebSocket_1)"), "{shown}");
}
