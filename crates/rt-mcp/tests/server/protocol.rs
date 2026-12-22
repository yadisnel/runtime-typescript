//! The messages of the protocol, in the revisions with `initialize` and in the one without it.

use rt_json_core::Value;
use rt_mcp::server::serve;

use crate::support::{Project, ask, at, json, modern, text};

#[test]
fn a_session_that_starts_with_initialize_has_the_revision_it_asks_for() {
    let project = Project::new(&[]);
    let server = project.server();
    for (asked, given) in [("2025-06-18", "2025-06-18"), ("2025-11-25", "2025-11-25"), ("2024-11-05", "2025-11-25")] {
        let params = format!(r#"{{"protocolVersion":"{asked}","capabilities":{{}}}}"#);
        let answer = ask(&server, "initialize", &params);
        assert_eq!(text(&answer, "result/protocolVersion"), given);
        assert_eq!(text(&answer, "result/serverInfo/name"), "rt");
        for name in ["tools", "resources", "prompts"] {
            assert!(at(&answer, &format!("result/capabilities/{name}")).as_object().is_some(), "{name}");
        }
        assert!(at(&answer, "result/resultType").is_null());
    }
    assert_eq!(ask(&server, "ping", "{}").get("result"), Some(&json("{}")));
}

#[test]
fn a_request_with_its_revision_needs_no_session() {
    let server = Project::new(&[]).server();
    let answer = ask(&server, "server/discover", &modern("2026-07-28", &[]));
    assert_eq!(at(&answer, "result/supportedVersions"), &json(r#"["2026-07-28"]"#));
    for method in ["server/discover", "tools/list", "resources/list", "resources/templates/list", "prompts/list"] {
        let answer = ask(&server, method, &modern("2026-07-28", &[]));
        assert_eq!(text(&answer, "result/resultType"), "complete", "{method}");
        assert_eq!(text(&answer, "result/cacheScope"), "public", "{method}");
        assert!(at(&answer, "result/ttlMs").as_i64().is_some(), "{method}");
        let info = at(&answer, "result/_meta").get("io.modelcontextprotocol/serverInfo").expect("the server");
        assert_eq!(text(info, "name"), "rt");
    }
    let call = [("name", "rt_routes".into())];
    let answer = ask(&server, "tools/call", &modern("2026-07-28", &call));
    assert_eq!(text(&answer, "result/resultType"), "complete");
    assert!(at(&answer, "result/ttlMs").is_null(), "the answer of a tool is not kept");
}

#[test]
fn a_request_with_a_wrong_revision_is_refused() {
    let server = Project::new(&[]).server();
    let answer = ask(&server, "tools/list", &modern("2099-01-01", &[]));
    assert_eq!(at(&answer, "error/code").as_i64(), Some(-32022));
    assert_eq!(at(&answer, "error/data"), &json(r#"{"supported":["2026-07-28"],"requested":"2099-01-01"}"#));
    let without = r#"{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28"}}"#;
    for (method, params) in [("tools/list", without), ("server/discover", "{}")] {
        assert_eq!(at(&ask(&server, method, params), "error/code").as_i64(), Some(-32602), "{method}");
    }
    for method in ["ping", "initialize"] {
        let answer = ask(&server, method, &modern("2026-07-28", &[]));
        assert_eq!(at(&answer, "error/code").as_i64(), Some(-32601), "{method}");
    }
}

#[test]
fn what_is_not_a_request_the_server_knows_is_an_error_of_the_protocol() {
    let server = Project::new(&[]).server();
    let code = |method: &str, params: &str| at(&ask(&server, method, params), "error/code").as_i64();
    assert_eq!(code("tools/other", "{}"), Some(-32601));
    assert_eq!(code("tools/call", r#"{"name":"rt_other"}"#), Some(-32602));
    assert_eq!(code("tools/call", "{}"), Some(-32602));
    assert_eq!(code("tools/call", r#"{"name":"rt_check","arguments":[]}"#), Some(-32602));
    assert_eq!(code("tools/list", r#"{"cursor":"x"}"#), Some(-32602), "every list has one page");
    let refused = |text: &str| at(&server.reply(text.as_bytes()).body.expect("an answer"), "error/code").as_i64();
    assert_eq!(refused("{"), Some(-32700));
    assert_eq!(refused("[]"), Some(-32600));
    let notified = server.reply(br#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#);
    assert_eq!((notified.status, notified.body), (202, None));
}

#[test]
fn a_message_is_a_line_of_the_input_and_of_the_output() {
    let server = Project::new(&[]).server();
    let input = "{\"jsonrpc\":\"2.0\",\"id\":\"a\",\"method\":\"ping\"}\n\n{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\r\n{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\"}";
    let mut output = Vec::new();
    serve(&mut input.as_bytes(), &mut output, &server).expect("a session");
    let output = String::from_utf8(output).expect("UTF-8");
    let lines: Vec<Value> = output.lines().map(json).collect();
    assert_eq!(lines.len(), 2, "{output}");
    assert_eq!((text(&lines[0], "id"), at(&lines[1], "id").as_i64()), ("a", Some(2)));
    assert!(output.ends_with('\n'));
}
