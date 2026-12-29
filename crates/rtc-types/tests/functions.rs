//! The server functions of a program: which exports of its `*.server.ts` files have a URL (044 FR-002), and their names in
//! it (D-013).

use std::collections::HashMap;

use rtc_syntax::parse::{FileKind, parse_file};
use rtc_types::ir::{FunctionKind, ServerFunction};
use rtc_types::{ANSWERS, Checked, FUNCTIONS, File, Linked, check_linked};

/// The types of the numbers of rt.
const ENVIRONMENT: &str = include_str!("../../rt-project/templates/new/rt-env.d.ts");
/// What `std/http/fn/` has, as far as the checker looks at it.
const LIBRARY: &str = "export abstract class Called { name$ = \"\"; }
export class Query<I, O> extends Called {
  constructor(readonly run: (input: I) => O) { super(); }
  call(input: I): O { return this.run(input); }
}
export class Action<I, O> extends Called {
  constructor(readonly run: (input: I) => O) { super(); }
}
export class FormAction<I, O> extends Called {
  constructor(readonly run: (input: I) => O) { super(); }
}
export class Task<I> { constructor(readonly run: (input: I) => void) {} }
export function query<I, O>(run: (input: I) => O): Query<I, O> { return new Query(run); }
export function action<I, O>(run: (input: I) => O): Action<I, O> { return new Action(run); }
export function formAction<I, O>(run: (input: I) => O): FormAction<I, O> { return new FormAction(run); }
export function task<I>(run: (input: I) => void): Task<I> { return new Task(run); }
export interface Exported { readonly name: string; readonly label: string; readonly of: Called }
export function withFunctions<A>(all: readonly Exported[], app: A): A {
  if (all.length === 0) { throw new Error(); }
  return app;
}
";
const MAIN: &str = "import \"./likes.server.ts\";\nexport default { fetch: (req: Request) => new Response(req.url) };";

/// Checks a program with the application `main` and the file `name` with the text `server`.
fn check_program(main: &str, name: &str, server: &str) -> Checked {
    let library = "rt:http/functions";
    let linked = |name, text, imports: Vec<(&str, usize)>| Linked {
        file: File { name, text },
        module: parse_file(str::as_bytes(text), FileKind::Ts).program,
        imports: imports.into_iter().map(|(specifier, at)| (specifier.to_owned(), at)).collect::<HashMap<_, _>>(),
    };
    let program = vec![
        linked("main.ts", main, vec![("./likes.server.ts", 1)]),
        linked(name, server, vec![(library, 2)]),
        linked(ANSWERS, LIBRARY, Vec::new()),
    ];
    check_linked(program, ENVIRONMENT)
}

fn functions(name: &str, server: &str) -> Vec<ServerFunction> {
    let server = format!("import {{ action, formAction, query, task }} from \"rt:http/functions\";\n{server}");
    let checked = check_program(MAIN, name, &server);
    assert_eq!(checked.diagnostics, [], "{server}");
    checked.link().program.functions.map(|functions| functions.all).unwrap_or_default()
}

/// The name of the only function of `server`, in the file `likes.server.ts`.
fn name_of(server: &str) -> String {
    let [found] = &functions("likes.server.ts", server)[..] else { panic!("one function: {server}") };
    found.name.clone()
}

#[test]
fn the_exports_that_the_library_made_have_a_url() {
    let server = "export const save = action((id: i32) => id > 1);
export const list = query((text: string) => [text]);
export const join = formAction((name: string) => name);
export const later = task((_: string) => {});
const own = query((id: i32) => id);
export const other = 1;
export function helper(): number { return own.call(1) + other; }
const wrapped = <I, O>(run: (input: I) => O) => action(run);
const last = wrapped((text: string) => text);
export { last as renamed };
export default query((id: i32) => id);";
    let found = functions("likes.server.ts", server);
    let shown: Vec<(&str, FunctionKind)> = found.iter().map(|one| (one.export.as_str(), one.kind)).collect();
    let (query, action) = (FunctionKind::Query, FunctionKind::Action);
    assert_eq!(
        shown,
        [("default", query), ("join", FunctionKind::Form), ("list", query), ("renamed", action), ("save", action)]
    );
}

#[test]
fn only_the_files_of_the_server_have_functions() {
    let server = "export const list = query((text: string) => text);";
    assert_eq!(functions("likes.server.ts", server).len(), 1);
    assert_eq!(functions("likes.ts", server), []);
}

#[test]
fn the_server_calls_the_functions_before_the_application() {
    let server = "import { query } from \"rt:http/functions\";\nexport const list = query((text: string) => text);";
    let checked = check_program(MAIN, "likes.server.ts", server);
    assert_eq!(checked.diagnostics, []);
    let program = checked.link().program;
    let written = program.functions.as_ref().expect("the functions");
    let name = &written.all[0].name;
    let entry = format!("{{ name: \"{name}\", label: \"likes.server.ts#list\", of: f0 }}");
    assert!(written.text.contains(&entry), "{}", written.text);
    let place = |name: &str| program.modules.iter().position(|module| module.name == name).expect("the module");
    assert!(program.modules[place("rt:application.ts")].imports.contains(&program.modules[place(FUNCTIONS)].file));
    assert!(place(FUNCTIONS) < place("rt:application.ts"));
}

#[test]
fn a_program_without_an_application_serves_no_functions() {
    let server = "import { query } from \"rt:http/functions\";\nexport const list = query((text: string) => text);";
    for main in ["import \"./likes.server.ts\";", "import \"./likes.server.ts\";\nexport default 1;"] {
        let checked = check_program(main, "likes.server.ts", server);
        assert_eq!(checked.diagnostics, [], "{main}");
        let program = checked.link().program;
        assert!(program.functions.is_none(), "{main}");
        assert!(program.modules.iter().all(|module| module.name != FUNCTIONS), "{main}");
    }
}

#[test]
fn a_name_is_a_hash_in_base_32() {
    let name = name_of("export const list = query((text: string) => text);");
    assert_eq!(name.len(), 13, "{name}");
    assert!(name.bytes().all(|byte| byte.is_ascii_lowercase() || (b'2'..=b'7').contains(&byte)), "{name}");
}

/// What changes nothing of the data of a function keeps its name, so that the clients of an older executable still call it.
#[test]
fn a_function_that_does_not_change_keeps_its_name() {
    let same = [
        "interface Item { id: i32; tag?: \"a\" | \"b\"; inside: Item[] }
         export const list = query((item: Item) => item.id);",
        "type Other = \"b\" | \"a\";\nconst before = \"b\";
         interface Entry { inside: Entry[]; tag?: Other; readonly id: i32 }
         export const list = query((entry: Entry) => before.length > 9 ? 1 : entry.id);",
    ];
    assert_eq!(name_of(same[0]), name_of(same[1]));
}

#[test]
fn another_signature_or_another_place_is_another_name() {
    let base = "export const list = query((_: string): i32 => 1);";
    let others = [
        "export const lists = query((_: string): i32 => 1);",
        "export const list = query((_: string): i64 => 1);",
        "export const list = query((_: string | null): i32 => 1);",
        "export const list = query((_: string): Date => new Date());",
        "export const list = query((_: string): Map<string, i32> => new Map());",
        "export const list = query((_: string): Map<string, i64> => new Map());",
        "export const list = query((_: string): { a: i32 } => ({ a: 1 }));",
        "export const list = query((_: string): { a?: i32 } => ({ a: 1 }));",
    ];
    let mut names: Vec<String> = others.iter().copied().chain([base]).map(name_of).collect();
    names.extend(functions("other.server.ts", base).into_iter().map(|found| found.name));
    let all = names.len();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), all);
}
