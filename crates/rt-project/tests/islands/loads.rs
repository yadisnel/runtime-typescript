//! The modules that an island loads with `import()`: where a call may be, and what the browser gets.

use rt_project::analysis::Analysis;
use rtc_resolve::provider::MemoryProvider;

use crate::{built, found};

const REFUSED: &str = "strict::dynamic-import";
const PART: &str = "export const text = \"of the part\";\nexport function f(n: number): number { return n + 1; }\n";
const SERVER: &str = "export const secret = \"the-key-of-the-shop\";\n";

/// A project whose `src/page.tsx`, after its import of `rt:ui`, is `page`.
fn project(page: &str) -> Analysis {
    let mut provider = MemoryProvider::default();
    let main = "import \"./page.tsx\";\nexport default { fetch: () => new Response(\"\") };\n";
    let page = format!("import {{ island }} from \"rt:ui\";\nexport const uses = [island].length;\n{page}");
    for (name, text) in [("main.ts", main), ("page.tsx", &page), ("part.ts", PART), ("data.server.ts", SERVER)] {
        provider.insert_file(&format!("/p/src/{name}"), text.as_bytes().to_vec());
    }
    built(provider, true)
}

fn codes(analysis: &Analysis) -> Vec<&str> {
    found(analysis).into_iter().map(|(code, _)| code).collect()
}

#[test]
fn an_island_loads_a_module_that_has_its_own_file() {
    let analysis = project(
        "import { onMount } from \"rt:ui\";\n\
         async function show() { console.log((await import(\"./part.ts\")).text); }\n\
         function Shown() {\n  onMount(() => { void show(); });\n\
         \x20 return <button onClick={() => import(\"./part.ts\").then((part) => console.log(part.f(1)))}>a</button>;\n}\n\
         export const A = island(Shown);\n",
    );
    assert_eq!(found(&analysis), []);
    let with_part: Vec<&str> = (analysis.assets.outputs.iter())
        .filter(|output| String::from_utf8_lossy(&output.plain).contains("of the part"))
        .map(|output| output.name.as_str())
        .collect();
    assert!(matches!(with_part[..], [name] if name.starts_with("part.")), "{with_part:?}");
    let page = analysis.assets.outputs.iter().find(|output| output.name.starts_with("page.")).expect("the island");
    assert!(String::from_utf8_lossy(&page.plain).contains(&format!("import(\"./{}\")", with_part[0])));
}

#[test]
fn a_call_that_a_server_would_run_is_an_error() {
    let cases = [
        ("no island", "export async function f() { return (await import(\"./part.ts\")).text; }\n"),
        (
            "the module",
            "const part = import(\"./part.ts\");\nfunction Shown() { return <p onClick={() => console.log(part)}>a</p>; }\nexport const A = island(Shown);\n",
        ),
        (
            "the component",
            "function Shown() {\n  const part = import(\"./part.ts\");\n  return <p onClick={() => console.log(part)}>a</p>;\n}\nexport const A = island(Shown);\n",
        ),
        (
            "a parameter",
            "function g(part = import(\"./part.ts\")) { return part; }\nfunction Shown() { return <p onClick={() => g()}>a</p>; }\nexport const A = island(Shown);\n",
        ),
        (
            "a class",
            "class K { part = import(\"./part.ts\"); }\nfunction Shown() { return <p onClick={() => console.log(new K().part)}>a</p>; }\nexport const A = island(Shown);\n",
        ),
    ];
    for (name, page) in cases {
        let analysis = project(page);
        assert_eq!(codes(&analysis), [REFUSED], "{name}: {:?}", found(&analysis));
        assert_eq!(analysis.assets.outputs.len(), 0, "{name}");
    }
}

#[test]
fn a_module_of_the_server_is_not_loaded() {
    let analysis = project(
        "function Shown() {\n\
         \x20 return <p onClick={async () => console.log((await import(\"./data.server.ts\")).secret)}>a</p>;\n}\n\
         export const A = island(Shown);\n",
    );
    assert_eq!(codes(&analysis), ["module::server-in-client"]);
    let texts = analysis.assets.outputs.iter().map(|output| String::from_utf8_lossy(&output.plain));
    assert_eq!(texts.filter(|text| text.contains("the-key-of-the-shop")).count(), 0);
}

#[test]
fn what_a_module_does_not_export_is_an_error() {
    let analysis = project(
        "function Shown() {\n\
         \x20 return <p onClick={async () => console.log((await import(\"./part.ts\")).other)}>a</p>;\n}\n\
         export const A = island(Shown);\n",
    );
    assert_eq!(found(&analysis).len(), 1, "{:?}", found(&analysis));
    assert!(found(&analysis)[0].1.contains("'other'"), "{:?}", found(&analysis));
}
