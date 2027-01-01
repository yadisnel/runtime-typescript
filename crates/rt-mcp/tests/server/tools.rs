//! What each tool answers.

use rt_json_core::Value;
use rt_mcp::project::Built;
use rt_mcp::tools::TOOLS;

use crate::support::{Project, ask, at, called, json, text};

const TOTAL: &str = "/**\n * Adds the prices of an order.\n * @example\n * total([1, 2]);\n */\nexport function total(prices: number[]) {\n  let sum = 0;\n  for (const price of prices) sum += price;\n  return sum;\n}\n";
const MAIN: &str = "import { total } from \"./total\";\nexport const all = total([1]);\n";

fn names(value: &Value, list: &str, name: &str) -> Vec<String> {
    let all = at(value, list).as_array().expect("a list");
    all.iter().map(|one| text(one, name).to_owned()).collect()
}

#[test]
fn every_tool_says_what_it_takes_what_it_gives_and_whether_it_changes_files() {
    let project = Project::new(&[]);
    let answer = ask(&project.server(), "tools/list", "{}");
    let known = [
        "rt_check",
        "rt_fix",
        "rt_explain",
        "rt_docs",
        "rt_equivalent",
        "rt_type_at",
        "rt_routes",
        "rt_server_functions",
        "rt_test",
        "rt_build",
        "rt_run_route",
        "rt_registry_search",
    ];
    assert_eq!(names(&answer, "result/tools", "name"), known);
    for tool in at(&answer, "result/tools").as_array().expect("tools") {
        let name = text(tool, "name");
        assert!(!text(tool, "description").is_empty(), "{name}");
        for schema in ["inputSchema", "outputSchema"] {
            assert_eq!(text(tool, &format!("{schema}/type")), "object", "{name}");
        }
        let runs = ["rt_test", "rt_run_route"].contains(&name);
        let reads = !runs && !["rt_fix", "rt_build"].contains(&name);
        assert_eq!(at(tool, "annotations/readOnlyHint").as_bool(), Some(reads), "{name}");
        assert_eq!(at(tool, "annotations/destructiveHint").as_bool(), Some(runs || name == "rt_fix"), "{name}");
        assert_eq!(
            at(tool, "annotations/openWorldHint").as_bool(),
            Some(runs || name == "rt_registry_search"),
            "{name}"
        );
    }
}

#[test]
fn what_a_tool_gives_has_the_form_it_says() {
    let text = "var a: any = 1;\nexport { a };\n";
    let project = Project::new(&[("src/main.ts", text), ("src/total.ts", TOTAL), ("src/routes/index.ts", text)]);
    let cases = [
        ("rt_check", "{}"),
        ("rt_explain", r#"{"code":"strict::any"}"#),
        ("rt_docs", r#"{"query":"total"}"#),
        ("rt_equivalent", r#"{"from":"useState"}"#),
        ("rt_type_at", r#"{"file":"src/main.ts","line":1,"column":5}"#),
        ("rt_routes", "{}"),
        ("rt_server_functions", "{}"),
        ("rt_test", "{}"),
        ("rt_run_route", r#"{"method":"GET","path":"/","headers":{"a":"b"}}"#),
        ("rt_registry_search", r#"{"query":"dates"}"#),
        ("rt_build", "{}"),
        ("rt_fix", "{}"),
    ];
    assert_eq!(cases.len(), TOOLS.len());
    for (name, arguments) in cases {
        let made = project.call(name, arguments).expect(name);
        let tool = TOOLS.iter().find(|tool| tool.name == name).expect(name);
        assert_eq!(tool.output.refuse(&made, "the answer"), None, "{name}");
    }
}

#[test]
fn a_search_gives_the_packages_or_why_there_are_none() {
    let project = Project::new(&[]);
    let made = project.call("rt_registry_search", r#"{"query":"dates"}"#).expect("the packages");
    assert_eq!(names(&made, "packages", "name"), ["dates"]);
    let refused = project.call("rt_registry_search", r#"{"query":"none"}"#);
    assert_eq!(refused, Err("the registry does not answer".to_owned()));
}

#[test]
fn an_argument_that_a_tool_does_not_take_is_told() {
    let project = Project::new(&[]);
    let cases = [
        ("rt_check", r#"{"path":"src"}"#, "the arguments have no `path`; there is `paths`"),
        ("rt_check", r#"{"paths":"src"}"#, "`paths` is a list"),
        ("rt_check", r#"{"paths":[1]}"#, "`paths[0]` is a string"),
        ("rt_explain", "{}", "the arguments need `code`"),
        ("rt_routes", r#"{"all":true}"#, "the arguments have no `all`"),
        ("rt_type_at", r#"{"file":"src/main.ts","line":0,"column":1}"#, "`line` is a whole number from 1"),
        ("rt_type_at", r#"{"file":"src/main.ts","line":1.5,"column":1}"#, "`line` is a whole number from 1"),
    ];
    for (tool, arguments, why) in cases {
        assert_eq!(project.call(tool, arguments), Err(why.to_owned()), "{tool} {arguments}");
    }
}

#[test]
fn a_check_gives_the_diagnostics_with_their_rewrites() {
    let project = Project::new(&[("src/main.ts", "var a = 1;\nexport { a };\n"), ("tests/a.test.ts", "var b = 1;\n")]);
    let found = project.call("rt_check", "{}").expect("a check");
    assert_eq!(names(&found, "diagnostics", "file"), ["src/main.ts", "tests/a.test.ts"]);
    let first = at(&found, "diagnostics/0");
    assert_eq!((text(first, "code"), text(first, "edits/0/text")), ("strict::var", "let"));
    assert_eq!(at(first, "start"), &json(r#"{"line":1,"column":1,"offset":0}"#));
    let found = project.call("rt_check", r#"{"paths":["tests"]}"#).expect("a check");
    assert_eq!(names(&found, "diagnostics", "file"), ["tests/a.test.ts"]);
    project.write("src/main.ts", "export const a = 1;\n");
    let found = project.call("rt_check", r#"{"paths":["src/main.ts"]}"#).expect("a check");
    assert_eq!(found, json(r#"{"diagnostics":[]}"#), "each call reads the files again");
}

#[test]
fn a_wrong_manifest_is_a_diagnostic_of_the_check_and_a_reason_for_the_rest() {
    let project = Project::new(&[("src/main.ts", MAIN), ("src/total.ts", TOTAL)]);
    project.write("rt.toml", "[package]\nname = \"app\"\nversion = \"1.0.0\"\nother = 1\n");
    let found = project.call("rt_check", "{}").expect("a check");
    assert_eq!(names(&found, "diagnostics", "file"), ["rt.toml"]);
    let why = project.call("rt_routes", "{}").expect_err("no routes");
    assert!(why.contains("rt.toml:4:1") && why.contains("other"), "{why}");
}

#[test]
fn a_path_out_of_the_project_is_refused() {
    let project = Project::new(&[("src/main.ts", "export const a = 1;\n")]);
    let other = Project::new(&[("src/main.ts", "var a = 1;\nexport { a };\n")]);
    let path = other.0.join("src/main.ts");
    let path = path.to_str().expect("UTF-8");
    for (tool, arguments) in [
        ("rt_check", format!(r#"{{"paths":["{path}"]}}"#)),
        ("rt_fix", format!(r#"{{"paths":["{path}"]}}"#)),
        ("rt_type_at", format!(r#"{{"file":"{path}","line":1,"column":5}}"#)),
    ] {
        let why = project.call(tool, &arguments).expect_err(tool);
        assert!(why.ends_with("it is outside the project"), "{tool}: {why}");
    }
    assert!(other.read("src/main.ts").starts_with("var"));
    let why = project.call("rt_check", r#"{"paths":["src/none.ts"]}"#).expect_err("no file");
    assert!(why.contains("src/none.ts"), "{why}");
}

#[test]
fn a_fix_writes_the_files_and_says_what_changed() {
    let files =
        [("src/main.ts", "var a = 1;\nexport { a };\n"), ("tests/a.test.ts", "// é\nvar b = 1;\nif (b == 1) b;\n")];
    let project = Project::new(&files);
    let made = project.call("rt_fix", r#"{"paths":["src/main.ts"]}"#).expect("a fix");
    let edit = r#"{"edits":[{"file":"src/main.ts","start":0,"end":3,"text":"let"}],"applied":true}"#;
    assert_eq!(made, json(edit));
    assert_eq!(project.read("src/main.ts"), "let a = 1;\nexport { a };\n");
    assert_eq!(project.read("tests/a.test.ts"), files[1].1, "it is not one of the paths");
    let made = project.call("rt_fix", r#"{"codes":["strict::var"]}"#).expect("a fix");
    assert_eq!(text(&made, "edits/0/file"), "tests/a.test.ts");
    assert_eq!(project.read("tests/a.test.ts"), "// é\nlet b = 1;\nif (b == 1) b;\n", "only the code it asks for");
    let nothing = json(r#"{"edits":[],"applied":false}"#);
    assert_eq!(project.call("rt_fix", r#"{"codes":["strict::var"]}"#), Ok(nothing));
    let why = project.call("rt_fix", r#"{"codes":["strict::vra"]}"#).expect_err("no code");
    assert_eq!(why, "there is no code `strict::vra`; the nearest: `strict::var`");
}

#[test]
fn an_explanation_has_its_page_and_its_examples() {
    let project = Project::new(&[]);
    let page = project.call("rt_explain", r#"{"code":"strict::var"}"#).expect("a page");
    assert!(text(&page, "text").starts_with("strict::var: "));
    assert!(text(&page, "wrong").contains("var "), "{page:?}");
    assert!(text(&page, "right").contains("let ") && !text(&page, "right").contains("var "), "{page:?}");
    assert!(project.call("rt_explain", r#"{"code":"none"}"#).expect_err("no code").starts_with("there is no code"));
}

#[test]
fn an_api_of_another_framework_has_its_equivalent() {
    let project = Project::new(&[]);
    let found = project.call("rt_equivalent", r#"{"from":"prisma.user.findMany"}"#).expect("a row");
    assert_eq!(names(&found, "equivalents", "framework"), ["Prisma"]);
    let row = at(&found, "equivalents/0");
    assert_eq!(text(row, "from/0"), "prisma.*.findMany");
    assert!(["rt", "example", "notes"].iter().all(|name| !text(row, name).is_empty()), "{row:?}");
    let found = project.call("rt_equivalent", r#"{"from":"findMany"}"#).expect("two rows");
    assert_eq!(names(&found, "equivalents", "framework"), ["Prisma", "Drizzle"]);
    let why = project.call("rt_equivalent", r#"{"from":"useStat"}"#).expect_err("no row");
    assert!(why.starts_with("there is no equivalence for `useStat`; the nearest: `useState`"), "{why}");
}

#[test]
fn a_search_finds_what_the_project_exports() {
    let files = [
        ("src/main.ts", MAIN),
        ("src/total.ts", TOTAL),
        (
            "src/lib/shapes.ts",
            "/** A figure. */\nexport interface Shape { area(): number }\nclass Tile implements Shape {\n  #side = 1;\n  constructor(readonly size: number) { this.#side = size; }\n  /** Its area. */\n  area(): number { return this.#side; }\n}\nexport { Tile as Square };\nexport type Id = string;\nexport const LIMIT = 3, NAMES: string[] = [];\nconst hidden = 1;\n",
        ),
    ];
    let project = Project::new(&files);
    let found = project.call("rt_docs", r#"{"query":"total"}"#).expect("a search");
    let total = json(
        r#"{"module":"src/total.ts","name":"total","signature":"function total(prices: number[]): number","doc":"Adds the prices of an order.","example":"total([1, 2]);"}"#,
    );
    assert_eq!(at(&found, "symbols/0"), &total);
    let found = project.call("rt_docs", r#"{"query":"","module":"src/lib/shapes.ts"}"#).expect("a module");
    assert_eq!(names(&found, "symbols", "name"), ["Shape", "Square", "Id", "LIMIT", "NAMES"]);
    let signatures = names(&found, "symbols", "signature");
    assert_eq!(signatures[0], "interface Shape { area(): number }");
    let class = "class Tile implements Shape {\n  constructor(readonly size: number);\n  area(): number;\n}";
    assert_eq!(signatures[1], class);
    assert_eq!(signatures[2], "type Id = string");
    assert_eq!(signatures[3], "const LIMIT: 3");
    assert_eq!(signatures[4], "const NAMES: string[]");
    let found = project.call("rt_docs", r#"{"query":"prices order"}"#).expect("a search");
    assert_eq!(names(&found, "symbols", "name"), ["total"], "the words are in its documentation");
    let why = project.call("rt_docs", r#"{"query":"","module":"rt:none"}"#).expect_err("no module");
    assert!(why.starts_with("there is no module `rt:none`"), "{why}");
}

#[test]
fn a_search_finds_what_needs_no_import() {
    let project = Project::new(&[]);
    let signature = |query: &str, name: &str| {
        let found = project.call("rt_docs", &format!(r#"{{"query":"{query}"}}"#)).expect("a search");
        let all = at(&found, "symbols").as_array().expect("symbols").to_vec();
        let one = all.iter().find(|one| text(one, "name") == name).unwrap_or_else(|| panic!("no {name}: {all:?}"));
        assert_eq!(text(one, "module"), "global");
        text(one, "signature").to_owned()
    };
    let pad = "padStart(maxLength: number, fillString?: string): string";
    assert_eq!(signature("padstart", "String.prototype.padStart"), pad);
    assert_eq!(signature("fromCharCode", "String.fromCharCode"), "fromCharCode(...codes: number[]): string");
    let sort = "sort(compareFn?: (a: T, b: T) => number): this";
    assert_eq!(signature("sort", "Array.prototype.sort"), sort);
    assert_eq!(signature("PI", "Math.PI"), "readonly PI: number");
    assert_eq!(signature("parseInt", "parseInt"), "function parseInt(string: string, radix?: number): number");
    assert_eq!(signature("setInterval", "setInterval").lines().count(), 2);
    let response = "new Response(body?: BodyInit | null, init?: ResponseInit): Response";
    assert_eq!(signature("Response", "Response"), response);
    assert!(signature("json", "Response.json").starts_with("json("));
    assert_eq!(signature("status", "Response.prototype.status"), "readonly status: number");
    assert!(signature("ResponseInit", "ResponseInit").starts_with("interface ResponseInit {\n"));
    assert_eq!(signature("crypto", "crypto"), "const crypto: Crypto");
    assert!(signature("String", "String").contains("String(value?: any): string"));
    let error = signature("TypeError", "TypeError");
    assert_eq!(error, "class TypeError extends Error {\n  override name: string;\n}");
    assert_eq!(signature("i32", "i32"), "type i32 = number");
    assert_eq!(signature("comptime", "comptime"), "function comptime<T>(f: () => T): T");
}

#[test]
fn a_search_finds_the_modules_of_the_toolchain() {
    let project = Project::new(&[]);
    project.write("toolchain/std/lang/string.ts", "export function inner(): void {}\n");
    project.write("toolchain/std/rtx/mod.ts", "export function odd(): void {}\n");
    project.write("toolchain/std/clock/mod.ts", "/** Reads the clock. */\nexport function now(): i64 { return 0; }\n");
    project.write("toolchain/std/clock/zones.ts", "export const zones: string[] = [];\n");
    let found = project.call("rt_docs", r#"{"query":"now","module":"rt:clock"}"#).expect("a search");
    let now = r#"{"symbols":[{"module":"rt:clock","name":"now","signature":"function now(): i64","doc":"Reads the clock."}]}"#;
    assert_eq!(found, json(now));
    let found = project.call("rt_docs", r#"{"query":"zones"}"#).expect("a search");
    assert_eq!(text(&found, "symbols/0/module"), "rt:clock/zones");
    for query in ["inner", "odd"] {
        let found = project.call("rt_docs", &format!(r#"{{"query":"{query}"}}"#)).expect("a search");
        assert!(!names(&found, "symbols", "name").contains(&query.to_owned()), "{query}");
    }
}

#[test]
fn the_type_at_a_position_is_that_of_the_value_there() {
    let main = "import { total } from \"./total\";\nconst é = 1, name: string | null = \"a\";\nif (name !== null) console.log(name);\nexport const all = total([1]);\n";
    let project = Project::new(&[("src/main.ts", main), ("src/total.ts", TOTAL)]);
    let ask = |line: u32, column: u32| {
        project.call("rt_type_at", &format!(r#"{{"file":"src/main.ts","line":{line},"column":{column}}}"#))
    };
    assert_eq!(ask(2, 14), Ok(json(r#"{"type":"string | null","symbol":"name"}"#)));
    assert_eq!(ask(3, 33), Ok(json(r#"{"type":"string","symbol":"name"}"#)), "after narrowing");
    assert_eq!(ask(4, 21), Ok(json(r#"{"type":"(prices: number[]) => number","symbol":"total"}"#)));
    assert_eq!(ask(4, 27), Ok(json(r#"{"type":"1"}"#)));
    assert_eq!(ask(9, 1), Err("`src/main.ts` has no value at 9:1".to_owned()));
    let why = project.call("rt_type_at", r#"{"file":"src","line":1,"column":1}"#).expect_err("a folder");
    assert_eq!(why, "`src` is not a TypeScript file");
}

#[test]
fn a_route_of_a_host_says_which() {
    let endpoint = "export function GET(): Response { return new Response(\"\"); }\n";
    let project = Project::new(&[("src/routes/a.ts", endpoint), ("src/routes/(host=api.test)/a.ts", endpoint)]);
    project.write("rt.toml", "[package]\nname = \"app\"\nversion = \"1.0.0\"\n\n[routing]\nhosts = [\"api.test\"]\n");
    let found = project.call("rt_routes", "{}").expect("the routes");
    let any = r#"{"pattern":"/a","methods":["GET"],"file":"src/routes/a.ts","kind":"endpoint"}"#;
    let own = r#"{"pattern":"/a","methods":["GET"],"file":"src/routes/(host=api.test)/a.ts","kind":"endpoint","host":"api.test"}"#;
    assert_eq!(found, json(&format!(r#"{{"routes":[{any},{own}]}}"#)));
}

#[test]
fn the_routes_have_their_methods() {
    let endpoint = "export function GET(): Response { return new Response(\"\"); }\nexport const POST = GET;\nexport const other = 1;\n";
    let project = Project::new(&[
        ("src/routes/api/users/[id].ts", endpoint),
        ("src/routes/api/broken.ts", "export function ("),
        ("src/routes/index.tsx", "export default function Home() { return null; }\n"),
        ("src/routes/robots.ts", "export default () => ({ rules: [] });\n"),
    ]);
    let found = project.call("rt_routes", "{}").expect("the routes");
    let robots = r#"{"pattern":"/robots.txt","methods":["GET"],"file":"src/routes/robots.ts","kind":"file"}"#;
    assert!(at(&found, "routes").as_array().expect("routes").contains(&json(robots)), "{found:?}");
    let tools = ask(&project.server(), "tools/list", "{}");
    let tools = at(&tools, "result/tools").as_array().expect("tools");
    let routes = tools.iter().find(|tool| text(tool, "name") == "rt_routes").expect("the tool");
    let kind = "outputSchema/properties/routes/items/properties/kind/description";
    assert_eq!(text(routes, kind), "`page`, `endpoint` or `file`, one made by a function such as `robots.txt`.");
    let id = r#"{"pattern":"/api/users/:id","methods":["GET","POST"],"file":"src/routes/api/users/[id].ts","kind":"endpoint"}"#;
    let all = at(&found, "routes").as_array().expect("routes");
    assert!(all.contains(&json(id)), "{all:?}");
    let home = r#"{"pattern":"/","methods":["GET"],"file":"src/routes/index.tsx","kind":"page"}"#;
    assert!(all.contains(&json(home)), "{all:?}");
    let broken = r#"{"pattern":"/api/broken","methods":[],"file":"src/routes/api/broken.ts","kind":"endpoint"}"#;
    assert!(all.contains(&json(broken)), "{all:?}");
}

#[test]
fn a_build_says_what_it_made_or_why_not() {
    let project = Project::new(&[]);
    let built = Built { ok: true, diagnostics: Vec::new(), said: "built `dist/app`\n".to_owned() };
    let made = called(&project.building(built), "rt_build", "{}");
    assert_eq!(made, Ok(json(r#"{"ok":true,"diagnostics":[],"output":"built `dist/app`"}"#)));
    let found = json(r#"{"code":"strict::var","severity":"error","message":"m","labels":[],"edits":[],"notes":[]}"#);
    let built = Built { ok: false, diagnostics: vec![found.clone()], said: String::new() };
    let made = called(&project.building(built), "rt_build", "{}").expect("an answer");
    assert_eq!((at(&made, "ok").as_bool(), at(&made, "diagnostics/0")), (Some(false), &found));
    assert!(at(&made, "output").is_null());
    std::fs::remove_file(project.0.join("rt.toml")).expect("no manifest");
    let why = project.call("rt_build", "{}").expect_err("no project");
    assert!(why.starts_with("there is no `rt.toml`"), "{why}");
}

#[test]
fn a_build_may_be_the_one_that_is_published() {
    let project = Project::new(&[]);
    let host = rt_mcp::project::Host {
        folder: project.0.clone(),
        manifest: None,
        toolchain: project.0.clone(),
        build: Box::new(|release| Built { ok: release, ..Built::default() }),
        test: Box::new(|_| Err("no tests".to_owned())),
        route: Box::new(|_| Err("no application".to_owned())),
        search: Box::new(|_| Err("no registry".to_owned())),
    };
    let server = rt_mcp::server::Server::new(host);
    for (arguments, release) in [("{}", false), (r#"{"release":false}"#, false), (r#"{"release":true}"#, true)] {
        let made = called(&server, "rt_build", arguments).expect("an answer");
        assert_eq!(at(&made, "ok").as_bool(), Some(release), "{arguments}");
    }
}

#[test]
fn the_tests_that_fail_are_told_with_their_difference() {
    let project = Project::new(&[]);
    let report = r#"{"seed":"1","files":[{"path":"tests/a.ts","tests":[
        {"name":"adds","problems":[]},
        {"name":"halves","problems":[{"text":"expected the value to equal:\n- 2\n+ 3","stack":"at a"}]},
        {"name":"both","problems":[{"text":"one"},{"text":"two"}]}],
        "others":[{"name":"file","problems":[{"text":"it ended"}]}]}]}"#;
    let server = project.testing(Box::new(move |asked| {
        assert_eq!((asked.filter.as_deref(), asked.paths.as_slice()), (Some("a"), &["tests".to_owned()][..]));
        Ok(json(report))
    }));
    let made = called(&server, "rt_test", r#"{"filter":"a","paths":["tests"]}"#);
    let wanted = r#"{"passed":1,"failed":[
        {"name":"halves","file":"tests/a.ts","message":"expected the value to equal:","diff":"- 2\n+ 3"},
        {"name":"both","file":"tests/a.ts","message":"one\ntwo"},
        {"name":"file","file":"tests/a.ts","message":"it ended"}]}"#;
    assert_eq!(made, Ok(json(wanted)));
}

#[test]
fn tests_that_do_not_compile_are_an_error() {
    let project = Project::new(&[]);
    let server = project.testing(Box::new(|_| Err("error[type::mismatch]".to_owned())));
    assert_eq!(called(&server, "rt_test", "{}"), Err("error[type::mismatch]".to_owned()));
}

#[test]
fn a_call_of_a_route_has_its_method_its_body_and_its_headers() {
    let project = Project::new(&[]);
    let made = project.call("rt_run_route", r#"{"method":"POST","path":"/a?b=1","body":"{}","headers":{"x-a":"1"}}"#);
    assert_eq!(made, Ok(json(r#"{"status":200,"headers":{"x-a":"1"},"body":"POST /a?b=1 {}"}"#)));
    let why = project.call("rt_run_route", r#"{"method":"GET","path":"a"}"#).expect_err("a wrong path");
    assert_eq!(why, "`a` is not the path of a request: it starts with `/`");
    let why = project.call("rt_run_route", r#"{"method":"GET","path":"/","headers":{"a":1}}"#).expect_err("a number");
    assert_eq!(why, "`headers` is an object of strings");
}

#[test]
fn a_tool_that_panics_says_that_rt_has_a_defect() {
    let project = Project::new(&[]);
    let host = rt_mcp::project::Host {
        folder: project.0.clone(),
        manifest: None,
        toolchain: project.0.clone(),
        build: Box::new(|_| panic!("no tree")),
        test: Box::new(|_| Err("no tests".to_owned())),
        route: Box::new(|_| Err("no application".to_owned())),
        search: Box::new(|_| Err("no registry".to_owned())),
    };
    let server = rt_mcp::server::Server::new(host);
    let why = called(&server, "rt_build", "{}").expect_err("a panic");
    assert_eq!(why, "rt has a defect that stopped `rt_build`: no tree");
    assert!(called(&server, "rt_routes", "{}").is_ok(), "the server goes on");
}
