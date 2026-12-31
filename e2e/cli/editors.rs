//! A session of `rt lsp` and one of `rt mcp` as the installed programs answer them, with every method, tool, resource
//! and prompt that they have.

#![cfg(target_os = "linux")]

use std::fs;
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use rt_e2e::toolchain::Toolchain;
use rt_pkg_test::serve;

const MANIFEST: &str = "[package]\nname = \"site\"\nversion = \"0.1.0\"\n";
const MAIN: &str = "\
import { Square } from \"./shapes.ts\";

/** The side of the square. */
const side = 3;
const shape = new Square( side );
console.log(shape.area(), side);
";
const SHAPES: &str = "\
export interface Shape {
  area(): number;
}

export class Square implements Shape {
  readonly side: number;

  constructor(side: number) {
    this.side = side;
  }

  area(): number {
    return this.side * this.side;
  }
}
";
const WRONG: &str = "var limit = 1;\nexport { limit };\n";
const ROUTE: &str = "export function GET(): Response {\n  return new Response(\"well\");\n}\n";
const FUNCTIONS: &str = "\
import { action } from \"rt:http\";

export const rename = action(async (_ctx, input: { name: string }): Promise<string> => input.name);
";
const TEST: &str = "\
import { expect, test } from \"rt:test\";

test(\"one and one\", () => {
  expect(1 + 1).toBe(2);
});
";
const FOUND: &str = r#"{"packages":[{"name":"dates","version":"1.0.0","description":"Dates."}]}"#;

/// A project with something for each question.
fn project(place: &Path) -> PathBuf {
    let project = place.join("site");
    if project.exists() {
        fs::remove_dir_all(&project).expect("the folder of the last run");
    }
    let address = serve(|_| (200, Vec::new(), FOUND.as_bytes().to_vec()));
    let manifest = format!("{MANIFEST}\n[registries]\ndefault = \"{address}\"\n");
    for (path, text) in [
        ("rt.toml", manifest.as_str()),
        ("src/main.ts", MAIN),
        ("src/shapes.ts", SHAPES),
        ("src/wrong.ts", WRONG),
        ("src/routes/health.ts", ROUTE),
        ("src/server/names.server.ts", FUNCTIONS),
        ("tests/sum.test.ts", TEST),
    ] {
        let path = project.join(path);
        fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
        fs::write(path, text).expect("the file");
    }
    project
}

/// What a program that reads `input` writes; it ends well and says nothing else.
fn talked(command: &mut Command, input: &[u8]) -> String {
    let command = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn().expect("rt starts");
    let mut stdout = child.stdout.take().expect("an output");
    // The answers are read while the questions go: together they are more than a pipe has room for.
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        stdout.read_to_string(&mut text).map(|_| text)
    });
    child.stdin.take().expect("an input").write_all(input).expect("the messages");
    let text = reader.join().expect("the reader").expect("UTF-8");
    let ran = child.wait_with_output().expect("rt ends");
    assert!(ran.status.success(), "{}: {}{text}", ran.status, String::from_utf8_lossy(&ran.stderr));
    text
}

fn request(id: usize, method: &str, params: &str) -> String {
    format!("{{\"jsonrpc\":\"2.0\",\"id\":{id},\"method\":\"{method}\",\"params\":{params}}}")
}

fn notice(method: &str, params: &str) -> String {
    format!("{{\"jsonrpc\":\"2.0\",\"method\":\"{method}\",\"params\":{params}}}")
}

/// The answer to the request `id`.
fn answer<'t>(messages: &[&'t str], id: usize) -> &'t str {
    let start = format!("\"id\":{id},");
    messages.iter().find(|message| message.contains(&start)).unwrap_or_else(|| panic!("no answer {id}: {messages:?}"))
}

/// A question of an editor: the method, the file, what goes in the parameters after it, and a part of the answer.
type Asked = (&'static str, &'static str, String, &'static str);

/// The place where `needle` starts in `text`, and `after` letters more.
fn position(text: &str, needle: &str, after: usize) -> String {
    let at = text.find(needle).expect("the text has it") + after;
    let line = text[..at].matches('\n').count();
    let character = at - text[..at].rfind('\n').map_or(0, |end| end + 1);
    format!("{{\"line\":{line},\"character\":{character}}}")
}

/// Every method that an editor asks.
fn questions() -> Vec<Asked> {
    let (main, shapes, wrong) = ("src/main.ts", "src/shapes.ts", "src/wrong.ts");
    let at = |needle: &str, after: usize| format!(",\"position\":{}", position(MAIN, needle, after));
    let whole = "{\"start\":{\"line\":0,\"character\":0},\"end\":{\"line\":6,\"character\":0}}";
    let (options, all) = (",\"options\":{\"tabSize\":2,\"insertSpaces\":true}", String::new);
    let renamed = at("shape =", 1) + ",\"newName\":\"figure\"";
    let interface = format!(",\"position\":{}", position(SHAPES, "Shape {", 1));
    let selected = format!(",\"positions\":[{}]", position(MAIN, "side );", 1));
    let fixes = format!(",\"range\":{whole},\"context\":{{\"diagnostics\":[]}}");
    vec![
        ("textDocument/completion", main, at("shape.area", 6), "\"label\":\"area\""),
        ("textDocument/hover", main, at("side );", 1), "The side of the square."),
        ("textDocument/definition", main, at("Square( ", 1), "src/shapes.ts"),
        ("textDocument/typeDefinition", main, at("shape.area", 1), "src/shapes.ts"),
        (
            "textDocument/references",
            main,
            at("side =", 1) + ",\"context\":{\"includeDeclaration\":true}",
            "src/main.ts",
        ),
        ("textDocument/implementation", shapes, interface, "src/shapes.ts"),
        ("textDocument/prepareRename", main, at("shape =", 1), "\"start\""),
        ("textDocument/rename", main, renamed, "\"newText\":\"figure\""),
        ("textDocument/codeAction", wrong, fixes, "\"newText\":\"let\""),
        ("textDocument/formatting", main, options.to_owned(), "\"newText\""),
        ("textDocument/signatureHelp", main, at("side );", 0), "new Square(side: number)"),
        ("textDocument/documentSymbol", shapes, all(), "\"name\":\"Square\""),
        ("textDocument/semanticTokens/full", main, all(), "\"data\":[0,"),
        ("textDocument/inlayHint", main, format!(",\"range\":{whole}"), "\"label\":\"side:\""),
        ("textDocument/foldingRange", shapes, all(), "\"startLine\":4"),
        ("textDocument/selectionRange", main, selected, "\"parent\""),
        ("textDocument/codeLens", "tests/sum.test.ts", all(), "Run the test"),
    ]
}

#[test]
fn an_editor_gets_an_answer_from_every_method() {
    let place = Path::new(env!("CARGO_TARGET_TMPDIR")).join("editor");
    let toolchain = Toolchain::install(&place);
    let project = project(&place);
    let uri = |path: &str| format!("file://{}/{path}", project.display());
    let questions = questions();
    let mut messages = vec![request(0, "initialize", "{}"), notice("initialized", "{}")];
    for path in ["src/main.ts", "src/wrong.ts"] {
        let text = fs::read_to_string(project.join(path)).expect("the file").replace('"', "\\\"").replace('\n', "\\n");
        let document =
            format!("\"uri\":\"{}\",\"languageId\":\"typescript\",\"version\":1,\"text\":\"{text}\"", uri(path));
        messages.push(notice("textDocument/didOpen", &format!("{{\"textDocument\":{{{document}}}}}")));
    }
    messages.push(notice("textDocument/didSave", "{}"));
    for (id, (method, path, more, _)) in (1..).zip(&questions) {
        messages.push(request(id, method, &format!("{{\"textDocument\":{{\"uri\":\"{}\"}}{more}}}", uri(path))));
    }
    let last = questions.len() + 1;
    messages.push(request(last, "workspace/symbol", "{\"query\":\"Squ\"}"));
    messages.push(request(last + 1, "shutdown", "null"));
    messages.push(notice("exit", "null"));
    let framed = |message: &String| format!("Content-Length: {}\r\n\r\n{message}", message.len());
    let input: String = messages.iter().map(framed).collect();
    let out = talked(toolchain.rt().arg("lsp").current_dir(&project), input.as_bytes());

    let told: Vec<&str> = out.split("Content-Length: ").collect();
    let published = |part: &&str| part.contains("textDocument/publishDiagnostics") && part.contains("strict::var");
    assert!(told.iter().any(published), "{out}");
    let abilities = answer(&told, 0);
    for (id, (method, _, _, wanted)) in (1..).zip(&questions) {
        let said = answer(&told, id);
        assert!(said.contains("\"result\"") && said.contains(wanted), "{method}: {wanted}: {said}");
        let name = method.split('/').nth(1).expect("the name of a method");
        let is_said = abilities.contains(&format!("\"{name}Provider\""));
        assert!(is_said || ["prepareRename", "formatting"].contains(&name), "{name}: {abilities}");
    }
    assert!(answer(&told, last).contains("\"name\":\"Square\""), "{}", answer(&told, last));
}

/// The tools with what each one takes and a part of what it gives, in an order where each one finds what it needs.
const TOOLS: [(&str, &str, &str); 13] = [
    ("rt_check", "{}", r#""code":"strict::var""#),
    ("rt_fix", "{}", r#""applied":true"#),
    ("rt_check", r#"{"paths":["src"]}"#, r#""diagnostics":[]"#),
    ("rt_explain", r#"{"code":"strict::var"}"#, r#""right":"#),
    ("rt_docs", r#"{"query":"Square"}"#, r#""module":"src/shapes.ts""#),
    ("rt_equivalent", r#"{"from":"useState"}"#, r#""framework":"#),
    ("rt_type_at", r#"{"file":"src/main.ts","line":5,"column":7}"#, r#""type":"Square""#),
    ("rt_routes", "{}", r#""pattern":"/health""#),
    ("rt_server_functions", "{}", r#""name":"rename""#),
    ("rt_test", "{}", r#""passed":1"#),
    ("rt_build", "{}", r#""ok":true"#),
    ("rt_run_route", r#"{"method":"GET","path":"/health"}"#, r#""body":"well""#),
    ("rt_registry_search", r#"{"query":"dates"}"#, r#""version":"1.0.0""#),
];
const RESOURCES: [(&str, &str); 5] = [
    ("rt://routes", "/health"),
    ("rt://server-functions", "rename"),
    ("rt://config", "name = "),
    ("rt://diagnostics", "diagnostics"),
    ("rt://docs/src%2Fshapes.ts", "Square"),
];
const PROMPTS: [(&str, &str, &str); 4] = [
    ("add-route", r#"{"path":"/users/:id"}"#, "src/routes/users/[id].ts"),
    ("add-server-function", r#"{"name":"greet"}"#, "greet"),
    ("add-migration", r#"{"name":"people"}"#, "people"),
    ("add-module", r#"{"name":"billing"}"#, "billing"),
];

#[test]
fn an_agent_gets_an_answer_from_every_tool_resource_and_prompt() {
    let place = Path::new(env!("CARGO_TARGET_TMPDIR")).join("agent");
    let toolchain = Toolchain::install(&place);
    let project = project(&place);
    let mut asked = vec![("initialize", r#"{"protocolVersion":"2025-11-25"}"#.to_owned(), "2025-11-25")];
    for (method, wanted) in
        [("tools/list", "rt_check"), ("resources/list", "rt://config"), ("prompts/list", "add-route")]
    {
        asked.push((method, "{}".to_owned(), wanted));
    }
    for (name, arguments, wanted) in TOOLS {
        asked.push(("tools/call", format!("{{\"name\":\"{name}\",\"arguments\":{arguments}}}"), wanted));
    }
    for (uri, wanted) in RESOURCES {
        asked.push(("resources/read", format!("{{\"uri\":\"{uri}\"}}"), wanted));
    }
    for (name, arguments, wanted) in PROMPTS {
        asked.push(("prompts/get", format!("{{\"name\":\"{name}\",\"arguments\":{arguments}}}"), wanted));
    }
    let lines: Vec<String> =
        (0..).zip(&asked).map(|(id, (method, params, _))| request(id, method, params) + "\n").collect();
    let out = talked(toolchain.rt().arg("mcp").current_dir(&project), lines.concat().as_bytes());
    let answers: Vec<&str> = out.lines().collect();
    assert_eq!(answers.len(), asked.len(), "{out}");
    for ((method, params, wanted), said) in asked.iter().zip(&answers) {
        let is_right = said.contains("\"result\"") && !said.contains("\"isError\":true") && said.contains(wanted);
        assert!(is_right, "{method} {params}: {wanted}: {said}");
    }
    for (name, ..) in TOOLS {
        assert!(answers[1].contains(&format!("\"name\":\"{name}\"")), "{name}: {}", answers[1]);
    }
    assert_eq!(answers[1].matches("\"name\":\"rt_").count(), TOOLS.len() - 1, "a tool without its question");
}
