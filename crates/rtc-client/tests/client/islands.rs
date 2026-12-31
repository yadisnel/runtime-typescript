//! The islands that a program has, the values that go to them and the server functions that they
//! call.

use std::collections::HashMap;

use crate::support::{checked, client, text};
use rtc_client::islands::{found, mark, place};
use rtc_client::props::{NotSerializable, check};
use rtc_client::{Functions, NOT_IN_BROWSER, SERVER_IN_CLIENT, Settings, Stub, Stubs, Wanted, write};
use rtc_swc::ast::{CallExpr, Decl, Expr, Lit, Module, ModuleDecl, ModuleItem};
use rtc_syntax::parse::{FileKind, parse_file};
use rtc_types::Checked;
use rtc_types::WireForm;
use rtc_types::ir::{FunctionKind, ServerFunction};

const UI: &str = "import { island } from \"rt:ui\";\n";

/// The call of the first exported constant of `module`.
fn call(module: &Module) -> &CallExpr {
    let calls = module.body.iter().find_map(|item| {
        let ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) = item else { return None };
        let Decl::Var(var) = &export.decl else { return None };
        let Some(Expr::Call(call)) = var.decls.first()?.init.as_deref() else { return None };
        Some(call)
    });
    calls.expect("a call")
}

/// The last argument of a call, when it is a text.
fn last(call: &CallExpr) -> Option<String> {
    let Expr::Lit(Lit::Str(text)) = call.args.last()?.expr.as_ref() else { return None };
    Some(text.value.to_string_lossy().into_owned())
}

/// The island of a program whose island has the props `props`.
fn of_props(props: &str) -> Checked {
    let code = format!("{UI}export const A = island((props: {props}) => props === undefined, undefined, \"\");\n");
    checked(&[("a.tsx", &code)])
}

fn refused(props: &str) -> Option<String> {
    let checked = of_props(props);
    let mut types = checked.program.types.clone();
    let island = found(&checked.program, &mut types).remove(0);
    let wrong = check(&checked.program, &mut types, island.props.expect("its props"));
    wrong.err().map(|NotSerializable { path, .. }| path)
}

/// The module of an island with the props `props`, in a release build.
fn with_props(props: &str) -> String {
    let checked = of_props(props);
    let mut types = checked.program.types.clone();
    let island = found(&checked.program, &mut types).remove(0);
    let wanted = Wanted { file: island.file, export: island.export.expect("an export"), props: island.props };
    let library = crate::support::library_text;
    let settings = Settings {
        is_release: true,
        is_hot: false,
        library: &library,
        messages: &HashMap::new(),
        stubs: &Likes(WireForm::Same, WireForm::Same),
        has_links: false,
        first: &[],
        served: &|name, _| format!("{name}.js"),
    };
    let client = write(&checked.program, &[wanted], &settings);
    assert_eq!(client.problems, []);
    text(&client, "a.js").to_owned()
}

#[test]
fn each_call_gets_the_argument_with_its_place() {
    for (arguments, count) in [("() => 1", 3), ("() => 1, { load: \"idle\" }", 3)] {
        let code = format!("{UI}export const A = island({arguments});\n");
        let mut module = parse_file(code.as_bytes(), FileKind::Ts).program.expect("a program");
        mark(&mut module);
        assert_eq!(call(&module).args.len(), count);
        assert_eq!(last(call(&module)).as_deref(), Some(""));
    }
    let code = "import { island } from \"./other.ts\";\nexport const A = island(() => 1);\n";
    let mut module = parse_file(code.as_bytes(), FileKind::Ts).program.expect("a program");
    mark(&mut module);
    assert_eq!(call(&module).args.len(), 1, "it is another function");
}

#[test]
fn an_island_is_known_by_its_export() {
    let code = format!(
        "{UI}export const A = island(() => 1, undefined, \"\");\nconst B = island(() => 1, undefined, \"\");\n\
         const C = island(() => 1, undefined, \"\");\nexport {{ B as Other }};\nexport const all = [B, C];\n\
         export default island(() => 1, undefined, \"\");\n"
    );
    let mut checked = checked(&[("a.tsx", &code)]);
    let mut types = checked.program.types.clone();
    let islands = found(&checked.program, &mut types);
    let exports: Vec<Option<&str>> = islands.iter().map(|island| island.export.as_deref()).collect();
    assert_eq!(exports, [Some("A"), Some("Other"), None, Some("default")]);
    let file = islands[0].file;
    place(&mut checked.program, file, islands[0].span, "rt.js#a.js#A");
    let module = checked.program.modules.iter().find(|module| module.file == file).expect("its module");
    assert_eq!(last(call(&module.ast)).as_deref(), Some("rt.js#a.js#A"));
}

#[test]
fn a_prop_that_cannot_travel_has_its_path() {
    assert_eq!(refused("{ a: number; b?: string; c: { d: Date[] } }"), None);
    assert_eq!(refused("{ a: Map<string, Set<i64>>; b: Uint8Array; c: URL | null }"), None);
    assert_eq!(refused("{ a: i64 & { readonly __min?: 1 }; b: string & { readonly __minLength?: 2 } }"), None);
    assert_eq!(refused("{ a: () => void }").as_deref(), Some("a"));
    assert_eq!(refused("{ a: { b: Promise<number>[] } }").as_deref(), Some("a.b[]"));
    assert_eq!(refused("{ a: Date | URL }").as_deref(), Some("a"), "both are texts");
    assert_eq!(refused("{ a: [string, ...i32[]] }"), None);
    assert_eq!(refused("{ a: [string, ...Date[]] }").as_deref(), Some("a"), "the place of each one is not known");
}

#[test]
fn the_browser_reads_the_props_by_their_type() {
    let plain = with_props("{ a: string; b: i32[] }");
    assert!(!plain.contains("Island"), "JSON has them already: {plain}");
    let made = with_props("{ a: Date; b: i64; c?: Date }");
    assert!(made.contains("date as ") && made.contains("integer as "), "{made}");
    assert!(made.contains("c:") && made.contains("===undefined?undefined:"), "{made}");
}

/// The server function `like`, with the forms of its input and its output.
struct Likes(WireForm, WireForm);

impl Stubs for Likes {
    fn stub(&self, _file: usize, name: &str) -> Option<Stub> {
        (name == "like").then(|| Stub {
            function: "action",
            url: "/_rt/fn/x".to_owned(),
            input: self.0.clone(),
            output: self.1.clone(),
        })
    }
}

#[test]
fn an_island_has_the_client_of_the_passkeys_and_no_more_of_them() {
    let made = |code: &str| {
        let code = format!("import {{ passkey }} from \"rt:auth\";\nexport {code}\n");
        client(&[("a.ts", &code)], &["f"], false)
    };
    let good = made("function f(): unknown { return passkey.client(); }");
    assert_eq!(good.problems, []);
    assert!(text(&good, "rt.js").contains("credentials.create"), "{}", text(&good, "rt.js"));
    assert!(good.modules.iter().all(|module| !module.text.contains("__Host-passkey")));
    // What no island reaches stays on the server.
    let both = "function f(): number { return 1; }\nexport const g = passkey.server;";
    assert_eq!(made(both).problems, []);
    let code = "function f(): unknown { return passkey.server; }";
    let problems: Vec<_> = made(code).problems.into_iter().map(|problem| (problem.code, problem.message)).collect();
    let message = "An island cannot use `server`, which has no code for the browser.";
    assert_eq!(problems, [(NOT_IN_BROWSER, message.to_owned())]);
}

#[test]
fn a_server_function_is_a_stub_and_the_rest_of_its_module_stays() {
    let server = "export const like = (n: number): number => n;\nexport const secret = \"not for a browser\";\n";
    let client = |code: &str, output: &'static str| {
        let stubs = Likes(WireForm::Scalar("number"), WireForm::Scalar(output));
        let checked = checked(&[("a.ts", code), ("b.server.ts", server)]);
        let library = crate::support::library_text;
        let named = |name: &str, _: &[u8]| format!("{name}.js");
        let settings = Settings {
            is_release: false,
            is_hot: false,
            library: &library,
            messages: &HashMap::new(),
            stubs: &stubs,
            has_links: false,
            first: &[],
            served: &named,
        };
        write(&checked.program, &[Wanted { file: 0, export: "f".to_owned(), props: None }], &settings)
    };
    let calls = "import { like } from \"./b.server.ts\";\nexport function f(): unknown { return like; }\n";
    let made = client(calls, "Date");
    assert_eq!(made.problems, []);
    let shown = text(&made, "a.js");
    assert!(shown.contains("const like = action(\"/_rt/fn/x\", numeral, date)"), "{shown}");
    let made =
        client("import { secret } from \"./b.server.ts\";\nexport function f(): string { return secret; }\n", "Date");
    assert_eq!(made.problems.iter().map(|problem| problem.code).collect::<Vec<_>>(), [SERVER_IN_CLIENT]);
    assert!(made.modules.iter().all(|module| !module.text.contains("not for a browser")));
    let made = client(calls, "decimal");
    assert_eq!(made.problems, []);
    let shown = text(&made, "a.js");
    assert!(shown.contains("const like = action(\"/_rt/fn/x\", numeral, exact)"), "{shown}");
    let made = client(calls, "Blob");
    assert_eq!(made.problems.iter().map(|problem| problem.code).collect::<Vec<_>>(), [NOT_IN_BROWSER]);
}

#[test]
fn each_kind_of_server_function_has_its_own_stub() {
    let number = rtc_types::intern::well_known::NUMBER;
    let one = |kind: FunctionKind| {
        let export = kind.name().to_owned();
        let (input_form, output_form) = Default::default();
        ServerFunction {
            file: 0,
            export,
            name: "x".to_owned(),
            kind,
            input: number,
            output: number,
            input_form,
            output_form,
        }
    };
    let all = FunctionKind::ALL.map(one);
    let stubs = Functions { all: &all, forms: &[], base: "/app/" };
    for kind in FunctionKind::ALL {
        let stub = stubs.stub(0, kind.name()).expect("a stub");
        assert_eq!((stub.function, stub.url.as_str()), (kind.name(), "/app/_rt/fn/x"));
    }
    assert_eq!(stubs.stub(1, "action"), None);
}
