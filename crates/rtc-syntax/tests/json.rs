//! JSON modules (006 FR-002): a `.json` file imported with `with { type: "json" }` becomes a module whose default
//! export is its value, as `JSON.parse` reads it, so its type is inferred from the content.

use rtc_syntax::codes::INVALID_JSON;
use rtc_syntax::json::{json_module_source, parse_json_module};
use rtc_syntax::parse::{PARSER_STACK, Parsed};

fn module(bytes: &'static [u8]) -> Parsed {
    std::thread::Builder::new()
        .stack_size(PARSER_STACK)
        .spawn(move || parse_json_module(bytes))
        .expect("a thread")
        .join()
        .expect("no panic")
}

#[test]
fn a_json_value_becomes_the_default_export() {
    let src = json_module_source(br#"{"name":"rt","n":[1,-2,3.5,1e400e0],"ok":true,"none":null}"#);
    assert!(src.is_err(), "1e400e0 is not JSON");
    let src = json_module_source(
        br#"{"name":"r\u00e9","n":[1,-2,3.5,-0,18446744073709551616],"ok":true,"none":null,"e":{}}"#,
    )
    .expect("JSON");
    assert_eq!(
        src,
        "export default {\"name\":\"ré\",\"n\":[1,-2,3.5e0,-0e0,18446744073709551616],\"ok\":true,\"none\":null,\"e\":{}};\n"
    );
    let parsed = module(br#"{"a":[1,2,{"b":"c"}],"__proto__":{"x":1}}"#);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    assert_eq!(parsed.program.expect("a module").body.len(), 1);
}

#[test]
fn a_proto_key_stays_an_own_property() {
    let src = json_module_source(br#"{"__proto__":[]}"#).expect("JSON");
    assert_eq!(src, "export default {[\"__proto__\"]:[]};\n");
}

#[test]
fn scalars_and_strings_with_line_separators_are_values() {
    assert_eq!(json_module_source(b" 7 ").expect("JSON"), "export default 7;\n");
    assert_eq!(json_module_source(b"[false]").expect("JSON"), "export default [false];\n");
    assert_eq!(json_module_source(b"\"a\\u2028b\"").expect("JSON"), "export default \"a\\u2028b\";\n");
    assert!(module(b"\"a\\u2028b\"").diagnostics.is_empty());
}

#[test]
fn text_that_is_not_json_is_one_diagnostic_at_its_place() {
    for (text, at) in [(&b"{\"a\":1,}"[..], 7), (b"{\"a\":1,\"a\":2}", 7), (b"// c\n1", 0), (b"[1] 2", 4), (b"", 0)] {
        let parsed = parse_json_module(text);
        assert!(parsed.program.is_none());
        assert_eq!(parsed.diagnostics.len(), 1, "{text:?}");
        assert_eq!((parsed.diagnostics[0].code, parsed.diagnostics[0].start), (INVALID_JSON, at), "{text:?}");
        assert!(parsed.diagnostics[0].message.starts_with("this file is not valid JSON"));
    }
}
