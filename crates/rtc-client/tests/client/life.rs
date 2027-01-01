//! What an island shows while its values change, wait and fail. `life.mjs` has the page.

use std::fs;
use std::path::Path;
use std::process::Command;

use crate::support::client;
use xtask::strict_suite::node_of_tests;

const PAGE: &str = include_str!("life.mjs");
const DOM: &str = include_str!("page.mjs");

/// What the page of the island `Part` of `code` prints in both builds, which is the same.
fn printed(name: &str, code: &str, args: &[&str]) -> Vec<String> {
    let run = |is_release: bool| {
        let made = client(&[("main.tsx", code)], &["Part"], is_release);
        assert_eq!(made.problems, []);
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("client-life-{name}-{is_release}"));
        fs::create_dir_all(&folder).expect("a folder");
        fs::write(folder.join("package.json"), "{\"type\":\"module\"}").expect("the package");
        fs::write(folder.join("life.mjs"), PAGE).expect("the page");
        fs::write(folder.join("page.mjs"), DOM).expect("its elements");
        for module in &made.modules {
            fs::write(folder.join(&module.name), &module.text).expect("a module");
        }
        let (_, island) = made.wanted[0].as_ref().expect("the island");
        let node = node_of_tests(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).expect("Node.js");
        let ran =
            Command::new(node).arg(folder.join("life.mjs")).arg(island).args(args).output().expect("Node.js runs");
        assert!(ran.status.success(), "{}", String::from_utf8_lossy(&ran.stderr));
        String::from_utf8(ran.stdout).expect("a text").lines().map(str::to_owned).collect::<Vec<_>>()
    };
    let development = run(false);
    assert_eq!(run(true), development);
    development
}

const FIELDS: &str = r#"import { type JSX, signal } from "rt:ui";

export function Part(): JSX.Element {
  const [note, setNote] = signal("one");
  const [size, setSize] = signal("m");
  const [isQuiet, setQuiet] = signal(true);
  const clear = (): void => {
    setNote("");
    setSize("m");
    setQuiet(false);
  };
  return (
    <div>
      <textarea onInput={(event) => setNote(event.currentTarget.value)}>{note()}</textarea>
      <select onChange={(event) => setSize(event.currentTarget.value)}>
        <option value="s" selected={size() === "s"}>S</option>
        <option value="m" selected={size() === "m"}>M</option>
      </select>
      <input value={150} max={200} type="range" />
      <video muted></video>
      <video muted={isQuiet()}></video>
      <button onClick={clear}>{note()} {size()}</button>
    </div>
  );
}
"#;

#[test]
fn a_field_has_the_value_of_its_signal_after_a_person_changed_it() {
    let shown = |note: &str, size: &str, sound: &str| {
        format!(
            "<div><textarea={note}><select={size}><input=150><video muted><video {sound}><button>{note} {size}</></>"
        )
    };
    let start = shown("one", "m", "muted");
    let (typed, chosen) = (shown("two", "m", "muted"), shown("two", "s", "muted"));
    let expected = [start.clone(), start, typed, chosen, shown("", "m", "loud")];
    assert_eq!(printed("fields", FIELDS, &["new", "type two", "choose s", "click 0"]), expected);
}

const FAILS: &str = r#"import { ErrorBoundary, type JSX, onMount, Show, signal } from "rt:ui";

const [isOn, setOn] = signal(true);

function Risky({ name }: { name: string }): JSX.Element {
  if (isOn()) {
    throw new Error(`no ${name}`);
  }
  return <b>{name}</b>;
}

function Late(): JSX.Element {
  onMount(() => {
    throw new Error("late");
  });
  return <b>late</b>;
}

export function Part(): JSX.Element {
  const [isShown, show] = signal(false);
  const fallback = (error: Error, reset: () => void): JSX.Element =>
    <button onClick={reset}>{error.message}</button>;
  return (
    <div>
      <ErrorBoundary fallback={fallback}><i>before</i><Risky name="a" /></ErrorBoundary>
      <ErrorBoundary fallback={fallback}><Show when={isShown()}><Risky name="b" /></Show></ErrorBoundary>
      <ErrorBoundary fallback={fallback}><Late /></ErrorBoundary>
      <button onClick={() => show(true)}>show</button>
      <button onClick={() => setOn(false)}>mend</button>
    </div>
  );
}
"#;

#[test]
fn a_boundary_has_the_error_of_a_component_that_fails_when_it_is_put_in_the_page() {
    let tail = "<button>late</><button>show</><button>mend</></>";
    let printed = printed("fails", FAILS, &["new", "click 2", "click 1", "click 4", "click 0", "click 0"]);
    let expected = [
        format!("<div><button>no a</>{tail}"),
        format!("<div><button>no a</><button>no b</>{tail}"),
        // It fails again.
        format!("<div><button>no a</><button>no b</>{tail}"),
        format!("<div><button>no a</><button>no b</>{tail}"),
        format!("<div><i>before</><b>a</><button>no b</>{tail}"),
        format!("<div><i>before</><b>a</><b>b</>{tail}"),
    ];
    assert_eq!(printed[1..], expected);
}

/// A component that reads its data in its body, as the server lets it do, and another one that reads it in its elements.
const WAITS: &str = r#"import { ErrorBoundary, type JSX, onCleanup, onMount, resource, signal, Suspense } from "rt:ui";

const [asked, setAsked] = signal(0);

async function named(id: number): Promise<string> {
  setAsked((count) => count + 1);
  await new Promise<void>((done) => {
    setTimeout(done, 5);
  });
  if (id > 2) {
    throw new Error("nobody");
  }
  return id === 1 ? "ann" : "bea";
}

function Body(): JSX.Element {
  const [id, setId] = signal(1);
  const [user] = resource(id, named);
  onMount(() => console.log("mounted"));
  onCleanup(() => console.log("gone"));
  const name = user();
  return <p>{name}<button onClick={() => setId(2)}>{user()}</button></p>;
}

function Elements(): JSX.Element {
  const [id, setId] = signal(1);
  const [user] = resource(id, named);
  return <p title={user()}>{user()}<button onClick={() => setId(3)}>next</button></p>;
}

export function Part(): JSX.Element {
  return (
    <div>
      <ErrorBoundary fallback={(error) => <b>{error.message}</b>}>
        <Suspense fallback="wait"><Body /></Suspense>
      </ErrorBoundary>
      <Suspense fallback="wait">
        <ErrorBoundary fallback={(error) => <b>{error.message}</b>}><Elements /></ErrorBoundary>
      </Suspense>
      {asked()}
    </div>
  );
}
"#;

#[test]
fn a_component_waits_for_its_data_wherever_it_reads_it() {
    let expected = [
        // The first call of `Body`, which had no value.
        "gone",
        "<div>waitwait2</>",
        "mounted",
        "<div><p>ann<button>ann</></><p>ann<button>next</></>2</>",
        "<div><p>ann<button>bea</></><p>ann<button>next</></>3</>",
        "<div><p>ann<button>bea</></><b>nobody</>4</>",
    ];
    assert_eq!(printed("waits", WAITS, &["new", "click 0", "click 1"]), expected);
}

const WRITTEN: &str = r#"import { type JSX, resource, Suspense } from "rt:ui";

async function named(): Promise<string> {
  await new Promise<void>((done) => {
    setTimeout(done, 5);
  });
  return "bea";
}

function User(): JSX.Element {
  const [user] = resource(() => 0, named);
  BODY
  return <p>{READ}</p>;
}

export function Part(): JSX.Element {
  return <div><Suspense fallback="wait"><User /></Suspense></div>;
}
"#;

#[test]
fn what_the_server_wrote_stays_while_the_browser_asks_for_the_data() {
    let elements = WRITTEN.replace("  BODY\n", "").replace("READ", "user()");
    let body = WRITTEN.replace("BODY", "const name = user();").replace("READ", "name");
    let expected = ["<div><p>ann</></>", "<div><p>bea</></>", "same page: true"];
    assert_eq!(printed("written-elements", &elements, &["written"]), expected);
    assert_eq!(printed("written-body", &body, &["written"]), expected);
}

const STORE: &str = r#"import { batch, type JSX, signal, store } from "rt:ui";

export function Part(): JSX.Element {
  const [state, change] = store<{ all: string[]; note?: string | undefined }>({ all: ["a", "b"] });
  const [count, setCount] = signal(0);
  let runs = 0;
  const seen = (): string => {
    runs += 1;
    return `${count()} ${runs}`;
  };
  const add = (): void =>
    batch(() => {
      setCount(1);
      batch(() => setCount(2));
      setCount(3);
    });
  return (
    <div>
      <p>{state.all[1] ?? "none"}</p>
      <p>{"note" in state ? "noted" : "plain"}</p>
      <p>{seen()}</p>
      <button onClick={() => change((now) => { now.all.length = 1; })}>cut</button>
      <button onClick={() => change((now) => { now.note = undefined; })}>note</button>
      <button onClick={add}>add</button>
    </div>
  );
}
"#;

#[test]
fn a_store_tells_of_a_shorter_list_and_a_new_property_and_a_batch_ends_with_the_outer_one() {
    let shown = |item: &str, note: &str, seen: &str| {
        format!("<div><p>{item}</><p>{note}</><p>{seen}</><button>cut</><button>note</><button>add</></>")
    };
    let start = shown("b", "plain", "0 1");
    let expected = [
        start.clone(),
        start,
        shown("none", "plain", "0 1"),
        shown("none", "noted", "0 1"),
        shown("none", "noted", "3 2"),
    ];
    assert_eq!(printed("store", STORE, &["new", "click 0", "click 1", "click 2"]), expected);
}

#[test]
fn an_island_that_leaves_the_page_before_the_browser_is_idle_does_not_begin() {
    assert_eq!(printed("gone", STORE, &["gone"]), [""]);
}

const BROKEN: &str = r#"import { batch, effect, type JSX, signal } from "rt:ui";

const [count, setCount] = signal(0);
effect(() => {
  if (count() === 1) {
    throw new Error("one");
  }
});
effect(() => console.log(`seen ${count()}`));

function add(): void {
  try {
    batch(() => setCount((before) => before + 1));
  } catch {
    console.log("caught");
  }
}

export function Part(): JSX.Element {
  return <button onClick={add}>{count()}</button>;
}
"#;

#[test]
fn an_effect_that_fails_does_not_stop_the_ones_after_it() {
    let shown = |count: u8| format!("<button>{count}</>");
    let expected = ["seen 0", &shown(0), &shown(0), "seen 1", "caught", &shown(1), "seen 2", &shown(2)];
    assert_eq!(printed("broken", BROKEN, &["new", "click 0", "click 0"]), expected);
}
