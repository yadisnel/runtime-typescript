//! The order in which the modules of a project run, those that its settings bring included.

use std::collections::BTreeMap;

use rtc_resolve::provider::MemoryProvider;
use rtc_syntax::order::Order;

use super::built_with;

const SETTINGS: &str = "[jobs]\nleader = \"nats\"\n[cache]\nbackend = \"redis\"\n[observability]\nrum = true\n";
/// `last.ts` is found before `first.ts`, and runs after it.
const FILES: [(&str, &str); 6] = [
    (
        "main.ts",
        "import type { Never } from \"./never.ts\";\nimport { a } from \"./a.ts\";\nimport { b } from \"./b.ts\";\n
export type Known = Never;\nexport default { fetch: () => new Response(a + b) };\n",
    ),
    ("a.ts", "import { middle } from \"./middle.ts\";\nexport const a = middle;\n"),
    ("b.ts", "import { last } from \"./last.ts\";\nexport const b = last;\n"),
    (
        "middle.ts",
        "import { first } from \"./first.ts\";\nimport { last } from \"./last.ts\";\nexport const middle = first + last;\n",
    ),
    ("first.ts", "export const first = [\"first\"].join();\n"),
    ("last.ts", "export const last = [\"last\"].join();\n"),
];
const NEVER: &str = "export interface Never {\n  never: string;\n}\n";

#[test]
fn a_program_runs_its_modules_in_the_order_of_the_graph() {
    let mut provider = MemoryProvider::default();
    for (name, text) in FILES.into_iter().chain([("never.ts", NEVER)]) {
        provider.insert_file(&format!("/p/src/{name}"), text.as_bytes().to_vec());
    }
    let analysis = built_with(SETTINGS, provider, false);
    assert_eq!(analysis.found, []);
    let (graph, typed) = (&analysis.graph, &analysis.typed);
    let program = analysis.checked.link().program;
    // The checker adds modules of the language and the one of the application, which are not in the graph.
    let running = program.modules.iter().filter(|module| program.runs(module.file));
    let running: Vec<usize> = running.filter_map(|module| typed.get(module.file).copied()).collect();
    let expected: Vec<usize> = graph.order.iter().copied().filter(|id| typed.contains(id)).collect();
    let path = |id: &usize| graph.modules[*id].path.as_str();
    // Those of the language, with what they import, run before the first module whose code reads them.
    let is_of_language = |name: &str| ["rt:lang/", "rt:web/"].iter().any(|folder| name.starts_with(folder));
    let imports = |file: usize| program.module(file).map(|module| module.runs_after.clone()).unwrap_or_default();
    let mut first = Order::default();
    for module in program.modules.iter().filter(|module| is_of_language(&module.name)) {
        first.add(module.file, &imports);
    }
    let first: Vec<usize> = first.modules().iter().filter_map(|file| typed.get(*file).copied()).collect();
    let without_language = |all: &[usize]| -> Vec<String> {
        all.iter().filter(|id| !first.contains(id)).map(|id| path(id).to_owned()).collect()
    };
    assert_eq!(without_language(&running), without_language(&expected));
    let places: BTreeMap<&str, usize> = running.iter().enumerate().map(|(at, id)| (path(id), at)).collect();
    for module in ["http/jobs_nats.ts", "cache/redis.ts", "metrics/vitals.ts"] {
        assert!(places[module] < places["src/first.ts"], "{module}: {places:?}");
    }
    assert!(places["src/first.ts"] < places["src/last.ts"]);
    assert!(!places.contains_key("src/never.ts"));
}
