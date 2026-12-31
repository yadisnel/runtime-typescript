//! What an island takes of a module that runs only on the server: its server functions are calls, and nothing else of it is
//! in what the browser gets.

use rt_project::analysis::Analysis;
use rtc_diag::Code;
use rtc_resolve::provider::MemoryProvider;

use crate::{built, found};

/// Neither text may be in a file that the site serves.
const SECRETS: [&str; 2] = ["the-key-of-the-shop", "the-second-key"];
/// A module of the server without server functions.
const PLAIN: &str = "const KEY = \"the-key-of-the-shop\";\n\
    export interface Row { id: i32 }\n\
    export function secret(): string { return KEY; }\n\
    export default function whole(): string { return `${KEY}!`; }\n";
/// The functions of the one that has them too.
const FUNCTIONS: &str = "import { action, query } from \"rt:http\";\n\
    export const like = action((_, n: i32): i32 => {\n  console.log(KEY);\n  return n;\n});\n\
    export const list = query((_, n: i32): i32 => n);\n";
/// What does something when it runs.
const EFFECT: &str = "console.log(\"the-second-key\");\nexport const one = 1;\n";

/// The project of an island whose file begins with `imports`, and whose component begins with `code`. `functions` go
/// before the rest of the module of the server.
fn island(functions: &str, (imports, code): (&str, &str), others: &[(&str, &str)]) -> Analysis {
    let mut provider = MemoryProvider::default();
    let main = "import \"./page.tsx\";\nexport default { fetch: () => new Response(\"\") };\n";
    let page = format!(
        "import {{ island, useAction }} from \"rt:ui\";\n{imports}\n\
         export const uses = [useAction].length;\n\
         function Shown() {{\n  {code}\n  return <p>a</p>;\n}}\nexport const A = island(Shown);\n"
    );
    let server = format!("{functions}{PLAIN}");
    let own = [("main.ts", main), ("page.tsx", &page), ("data.server.ts", &server), ("effect.server.ts", EFFECT)];
    for (name, text) in own.iter().chain(others) {
        provider.insert_file(&format!("/p/src/{name}"), text.as_bytes().to_vec());
    }
    built(provider, true)
}

/// Every text that the site serves.
fn served(analysis: &Analysis) -> String {
    let files = analysis.assets.outputs.iter();
    files.map(|output| String::from_utf8_lossy(&output.plain)).collect::<Vec<_>>().join("\n")
}

/// The files between an island and the module of the server.
const NAMED: (&str, &str) = ("a.ts", "export { secret } from \"./data.server.ts\";\n");
const STAR: (&str, &str) = ("a.ts", "export * from \"./data.server.ts\";\n");
const SPACE: (&str, &str) = ("a.ts", "export * as data from \"./data.server.ts\";\n");
const STAR_OF_IT: (&str, &str) = ("b.ts", "export * from \"./a.ts\";\n");
const NAMED_OF_SPACE: (&str, &str) = ("b.ts", "export { data } from \"./a.ts\";\n");

/// The name of each case, the imports of the island, what its button does and the other files.
type Case = (&'static str, &'static str, &'static str, &'static [(&'static str, &'static str)]);

const REFUSED: [Case; 11] = [
    ("a name", "import { secret } from \"./data.server.ts\";", "console.log(secret());", &[]),
    ("the default", "import whole from \"./data.server.ts\";", "console.log(whole());", &[]),
    ("a namespace", "import * as x from \"./data.server.ts\";", "console.log(x.secret());", &[]),
    ("a name of another", "import { secret } from \"./a.ts\";", "console.log(secret());", &[NAMED]),
    ("a star", "import { secret } from \"./a.ts\";", "console.log(secret());", &[STAR]),
    ("a namespace of a name", "import * as x from \"./a.ts\";", "console.log(x.secret());", &[NAMED]),
    ("a namespace of a star", "import * as x from \"./a.ts\";", "console.log(x.secret());", &[STAR]),
    ("a namespace of another", "import { data } from \"./a.ts\";", "console.log(data.secret());", &[SPACE]),
    ("two stars", "import * as x from \"./b.ts\";", "console.log(x.secret());", &[STAR, STAR_OF_IT]),
    ("two names", "import { data } from \"./b.ts\";", "console.log(data.secret());", &[SPACE, NAMED_OF_SPACE]),
    ("what it does", "import \"./effect.server.ts\";", "console.log(1);", &[]),
];

#[test]
fn nothing_of_the_server_is_in_what_the_browser_gets() {
    let mut wrong = Vec::new();
    for (kind, functions) in [("plain", ""), ("with functions", FUNCTIONS)] {
        for (name, imports, code, others) in REFUSED {
            let analysis = island(functions, (imports, code), others);
            let codes: Vec<&str> = found(&analysis).iter().map(|(code, _)| *code).collect();
            if codes != [Code::ModuleServerInClient.name()] {
                wrong.push(format!("{name}, {kind}: {codes:?}"));
            }
            let text = served(&analysis);
            if SECRETS.iter().any(|secret| text.contains(secret)) {
                wrong.push(format!("{name}, {kind}: the browser gets the secret"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The language has no object of a module, so no code can read one whole.
#[test]
fn a_module_of_the_server_is_no_value() {
    let imports = "import * as x from \"./data.server.ts\";";
    for code in ["const { secret } = x; console.log(secret());", "console.log(x);"] {
        let analysis = island("", (imports, code), &[]);
        let codes: Vec<&str> = found(&analysis).iter().map(|(code, _)| *code).collect();
        assert_eq!(codes, ["strict::module-value"], "{code}");
        assert!(SECRETS.iter().all(|secret| !served(&analysis).contains(secret)), "{code}");
    }
}

#[test]
fn an_island_calls_a_server_function_by_every_form_of_import() {
    let cases: [Case; 5] = [
        ("a name", "import { like } from \"./data.server.ts\";", "console.log(useAction(like).length);", &[]),
        ("a namespace", "import * as x from \"./data.server.ts\";", "console.log(useAction(x.like).length);", &[]),
        ("a star", "import * as x from \"./b.ts\";", "console.log(useAction(x.like).length);", &[STAR, STAR_OF_IT]),
        (
            "a namespace of another",
            "import { data } from \"./a.ts\";",
            "console.log(useAction(data.like).length);",
            &[SPACE],
        ),
        (
            "a type",
            "import type { Row } from \"./data.server.ts\";",
            "const row: Row = { id: 1 }; console.log(row);",
            &[],
        ),
    ];
    let mut wrong = Vec::new();
    for (name, imports, code, others) in cases {
        let analysis = island(FUNCTIONS, (imports, code), others);
        let text = served(&analysis);
        if !found(&analysis).is_empty() || SECRETS.iter().any(|secret| text.contains(secret)) {
            wrong.push(format!("{name}: {:?}\n{text}", found(&analysis)));
        }
        if name != "a type" && !text.contains("/_rt/fn/") {
            wrong.push(format!("{name}: no call of the function"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The file of an island may be of the server too, and then no browser may load it.
#[test]
fn an_island_is_not_declared_in_a_module_of_the_server() {
    let own = "import { island } from \"rt:ui\";\nconst KEY = \"the-key-of-the-shop\";\n\
               export const Own = island(() => <p>{KEY}</p>);\n";
    // No other island imports it.
    let main = "import \"./page.tsx\";\nimport { Own } from \"./own.server.tsx\";\nexport const own = Own;\n\
                export default { fetch: () => new Response(\"\") };\n";
    let analysis = island("", ("", ""), &[("own.server.tsx", own), ("main.ts", main)]);
    let codes: Vec<&str> = found(&analysis).iter().map(|(code, _)| *code).collect();
    assert_eq!(codes, [Code::ModuleServerInClient.name()], "{:?}", found(&analysis));
    assert!(SECRETS.iter().all(|secret| !served(&analysis).contains(secret)));
}
