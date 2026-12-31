//! The code of an island changes while its page is open, and its signals have the same values. `hot.mjs` has the page.

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::process::Command;

use rtc_client::{Client, NoStubs, Settings, Wanted, shape, write};
use rtc_types::ir::Program;
use xtask::strict_suite::node_of_tests;

use crate::support::{checked, library_text, text};

const PAGE: &str = include_str!("hot.mjs");
const DOM: &str = include_str!("page.mjs");

/// An island with a signal of its module, two components with signals of the same name, a store and a field without a signal.
const FIRST: &str = r#"import { type JSX, signal, store } from "rt:ui";

const [total, setTotal] = signal(0);

function Part({ name }: { name: string }): JSX.Element {
  const [count, setCount] = signal(0);
  return <button onClick={() => setCount(count() + 1)}>{name}{count()}</button>;
}

export function Panel(): JSX.Element {
  const [size, setSize] = signal(1);
  const [state, setState] = store({ all: ["x"], at: { deep: 0 } });
  const grow = (): void => {
    setSize(size() + 1);
    setState((now) => {
      now.all.push("y");
      now.at.deep += 1;
    });
  };
  return (
    <div>
      <Part name="a" />
      <Part name="b" />
      <button onClick={() => setTotal(total() + 1)}>{total()}</button>
      <button onClick={grow}>{size()}{state.all.join("")}{state.at.deep}</button>
      <input name="note" />
    </div>
  );
}
"#;

/// The JavaScript of `Panel` in `code`, whose module is `name`.
fn built(code: &str, name: &str) -> Client {
    let checked = checked(&[("main.tsx", code)]);
    let served = |stem: &str, _: &[u8]| if stem == "main" { name.to_owned() } else { format!("{stem}.js") };
    let settings = Settings {
        is_release: false,
        is_hot: true,
        library: &library_text,
        messages: &HashMap::new(),
        stubs: &NoStubs,
        has_links: false,
        first: &[],
        served: &served,
    };
    let made = write(&checked.program, &[Wanted { file: 0, export: "Panel".to_owned(), props: None }], &settings);
    assert_eq!(made.problems, []);
    made
}

/// What the page prints when the code of its island is each one of `codes`, one after another.
fn printed(name: &str, codes: &[&str]) -> Vec<String> {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("client-hot-{name}"));
    fs::create_dir_all(&folder).expect("a folder");
    fs::write(folder.join("package.json"), "{\"type\":\"module\"}").expect("the package");
    fs::write(folder.join("hot.mjs"), PAGE).expect("the page");
    fs::write(folder.join("page.mjs"), DOM).expect("its elements");
    let mut places = Vec::new();
    let mut runtime: Option<String> = None;
    for (at, code) in codes.iter().enumerate() {
        let module = format!("main{at}.js");
        let made = built(code, &module);
        // The islands that are open run with the runtime of their page.
        let own = text(&made, "rt.js").to_owned();
        assert!(runtime.replace(own.clone()).is_none_or(|before| before == own), "another runtime");
        for module in &made.modules {
            fs::write(folder.join(&module.name), &module.text).expect("a module");
        }
        places.push(format!("./{module}#{}", made.wanted[0].as_ref().expect("the island").1));
    }
    let node = node_of_tests(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).expect("Node.js");
    let ran = Command::new(node).arg(folder.join("hot.mjs")).args(&places).output().expect("Node.js runs");
    assert!(ran.status.success(), "{}", String::from_utf8_lossy(&ran.stderr));
    String::from_utf8(ran.stdout).expect("a text").lines().map(str::to_owned).collect()
}

const START: &str = "<rt-island><div><button>a0</><button>b0</><button>0</><button>1x0</><input=></></></>";
const USED: &str = "<rt-island><div><button>a2</><button>b1</><button>3</><button>2xy1</><input=typed></></></>";
const TAKEN: &str = "true true true false";

#[test]
fn an_island_keeps_its_state_when_its_markup_changes() {
    // The second one uses more of the runtime, and has another part before what it had.
    let second = FIRST
        .replace("import { type JSX, signal, store }", "import { type JSX, Show, signal, store }")
        .replace("<div>\n", "<section>\n<Show when={size() > 1}><b>big</b></Show>\n")
        .replace("</div>", "<Part name=\"c\" />\n</section>");
    let shown = |a: u32| {
        format!(
            "<rt-island><section><b>big</><button>a{a}</><button>b1</><button>3</><button>2xy1</><input=typed></>\
             <button>c0</></></>"
        )
    };
    let expected = [START, USED, TAKEN, &shown(2), &shown(3)];
    assert_eq!(printed("markup", &[FIRST, &second]), expected);
    // One change after another.
    let third = FIRST.replace("<div>", "<main>").replace("</div>", "</main>");
    let of_third = |a: u32| USED.replace("div", "main").replace("a2", &format!("a{a}"));
    let expected = [START, USED, TAKEN, &shown(2), TAKEN, &of_third(2), &of_third(3)];
    assert_eq!(printed("twice", &[FIRST, &second, &third]), expected);
}

#[test]
fn a_signal_with_another_name_or_another_type_begins_again() {
    let second = FIRST
        .replace("const [size, setSize] = signal(1);", "const [size, setSize] = signal<number | null>(1);")
        .replace("setSize(size() + 1)", "setSize((size() ?? 0) + 1)")
        .replace("[total, setTotal]", "[sum, setSum]")
        .replace("setTotal(total() + 1)}>{total()}", "setSum(sum() + 1)}>{sum()}")
        .replace("at: { deep: 0 }", "at: { deep: 0, more: true }");
    let shown = |a: u32| {
        format!("<rt-island><div><button>a{a}</><button>b1</><button>0</><button>1x0</><input=typed></></></>")
    };
    assert_eq!(printed("types", &[FIRST, &second]), [START, USED, TAKEN, &shown(2), &shown(3)]);
}

#[test]
fn an_island_whose_new_code_fails_loads_the_page_again() {
    let second = FIRST.replace("  return (\n", "  if (size() > 1) throw new Error(\"no\");\n  return (\n");
    let printed = printed("fails", &[FIRST, &second]);
    assert!(printed.contains(&"reload".to_owned()), "{printed:?}");
}

/// The text of the type `ty` in a program that declares `types`.
fn shape_of(types: &str, ty: &str) -> Option<String> {
    let checked = checked(&[("main.ts", &format!("{types}\nexport function f(value: {ty}): void {{\n  value;\n}}\n"))]);
    let mut types = checked.program.types.clone();
    let ty = parameter(&checked.program, &mut types);
    shape(&checked.program, &mut types, ty)
}

/// The type of the parameter of `f`.
fn parameter(program: &Program, types: &mut rtc_types::intern::Interner) -> rtc_types::intern::TypeId {
    let symbol = program.symbols.iter().find(|symbol| symbol.file == 0 && symbol.name == "f").expect("the function");
    let function = types.expand(symbol.ty);
    let rtc_types::intern::Type::Object { calls, .. } = types.get(function) else { panic!("a function") };
    calls[0].params[0].ty
}

#[test]
fn a_type_is_what_its_values_are_and_not_its_name() {
    let one = "interface A { b?: string | null; a: Map<string, Date>; }";
    let same = "type X = null | string;\ninterface B { a: Map<string, Date>; b?: X; }";
    let text = shape_of(one, "A").expect("data");
    assert_eq!(shape_of(same, "B").as_ref(), Some(&text));
    assert_ne!(shape_of("interface A { b: string | null; a: Map<string, Date>; }", "A").as_ref(), Some(&text));
    let tree = "interface T { text: string; all: T[]; }";
    assert_eq!(shape_of(tree, "T"), shape_of(&tree.replace('T', "U"), "U"));
    assert_ne!(shape_of("", "[i32, string]"), shape_of("", "[string, i32]"));
    assert_ne!(shape_of("", "[i32, string]"), shape_of("", "[i32, string?]"));
    assert_eq!(shape_of("", "() => void"), None);
    assert_eq!(shape_of("class C { a = 1; f(): void {} }", "C"), None);
}
