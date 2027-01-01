//! What an island takes of the library and only the server has: the error is where the program takes it.

use rtc_client::{NOT_IN_BROWSER, Problem};

use crate::support::{checked, written};

/// The start of a module with an island that calls nothing.
const ISLAND: &str = "import { island, type JSX } from \"rt:ui\";\n\
    export const Like = island((): JSX.Element => <p>like</p>, { name: \"like\" });\n";

/// The file of each problem of the island `Like` of `files`, with its message and what is there, up to the end of the line.
fn found(files: &[(&str, &str)]) -> Vec<(String, String, String)> {
    let program = checked(files).program;
    let made = written(&program, &["Like"], false, &|name, _| format!("{name}.js"));
    let line = |text: &str, at: usize| text[at..].lines().next().unwrap_or_default().to_owned();
    let of = |problem: &Problem| {
        assert_eq!(problem.code, NOT_IN_BROWSER);
        let name = program.module(problem.file).expect("a module").name.clone();
        let Some((_, text)) = files.iter().find(|(own, _)| *own == name) else { panic!("an error in {name}") };
        (name, line(text, problem.span.lo.0 as usize - 1), problem.message.clone())
    };
    made.problems.iter().map(of).collect()
}

/// The message of the server function `name`.
fn function(name: &str) -> String {
    format!("`{name}` is a server function, which an island cannot have: export it from a `.server.ts` file.")
}

fn value(name: &str) -> String {
    format!("An island cannot use `{name}`, which has no code for the browser.")
}

#[test]
fn a_server_function_beside_an_island_is_one_error_at_its_call() {
    let code = format!(
        "import {{ action }} from \"rt:http\";\n{ISLAND}\
         const like = action((_ctx, post: number) => post + 1);\nexport const all = [like];\n"
    );
    let place = "action((_ctx, post: number) => post + 1);".to_owned();
    assert_eq!(found(&[("a.tsx", &code)]), [("a.tsx".to_owned(), place, function("like"))]);
}

#[test]
fn each_server_function_has_its_error() {
    let code = format!(
        "import * as http from \"rt:http\";\nimport {{ query as ask }} from \"rt:http\";\n{ISLAND}\
         export const one = ask((_ctx, post: number) => post);\n\
         export const other = http.action((_ctx, post: number) => post);\n\
         export default ask((_ctx, post: number) => post + 1);\n"
    );
    let unnamed = function("").replace("``", "The default export");
    let expected = [
        ("a.tsx".to_owned(), "ask((_ctx, post: number) => post);".to_owned(), function("one")),
        ("a.tsx".to_owned(), "http.action((_ctx, post: number) => post);".to_owned(), function("other")),
        ("a.tsx".to_owned(), "ask((_ctx, post: number) => post + 1);".to_owned(), unnamed),
    ];
    assert_eq!(found(&[("a.tsx", &code)]), expected);
}

/// Two statements use it, and it is in another file of the program.
#[test]
fn a_value_of_the_library_is_one_error_at_its_import() {
    let code = "import { island, type JSX } from \"rt:ui\";\nimport { first, second } from \"./b.ts\";\n\
        export const Like = island((): JSX.Element => <p>{first() + second()}</p>, { name: \"like\" });\n";
    let other = "import { readText } from \"rt:fs\";\n\
        export const first = (): string => String(readText(\"a\"));\n\
        export const second = (): string => String(readText(\"b\"));\n";
    let expected = [("b.ts".to_owned(), "readText } from \"rt:fs\";".to_owned(), value("readText"))];
    assert_eq!(found(&[("a.tsx", code), ("b.ts", other)]), expected);
}

/// What a server function calls is of the server too, and the island does not need it.
#[test]
fn what_a_server_function_uses_has_no_error_of_its_own() {
    let code = format!(
        "import {{ action }} from \"rt:http\";\nimport {{ readText }} from \"rt:fs\";\n{ISLAND}\
         const read = (name: string): Promise<string> => readText(name);\n\
         export const open = action((_ctx, name: string) => read(name));\n"
    );
    let place = "action((_ctx, name: string) => read(name));".to_owned();
    assert_eq!(found(&[("a.tsx", &code)]), [("a.tsx".to_owned(), place, function("open"))]);
}
