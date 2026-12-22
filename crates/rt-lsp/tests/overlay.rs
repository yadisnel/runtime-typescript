//! The open documents and the positions of the protocol (FR-002, FR-006).

use rt_json_core::{Value, parse};
use rt_lsp::overlay::{Document, Overlay, bytes, offset, position, range};
use rtc_diag::source_map::LineIndex;

fn json(text: &str) -> Value {
    parse(text.as_bytes()).expect("JSON")
}

fn change(from: (u32, u32), to: (u32, u32), text: &str) -> Value {
    let (line, character) = from;
    let start = format!(r#"{{"line":{line},"character":{character}}}"#);
    let (line, character) = to;
    json(&format!(r#"{{"range":{{"start":{start},"end":{{"line":{line},"character":{character}}}}},"text":"{text}"}}"#))
}

#[test]
fn positions_count_utf_16_units_from_zero() {
    let index = LineIndex::new("a😀b\r\nñ");
    for (byte, line, character) in [(0, 0, 0), (1, 0, 1), (5, 0, 3), (6, 0, 4), (8, 1, 0), (10, 1, 1)] {
        let at = json(&format!(r#"{{"line":{line},"character":{character}}}"#));
        assert_eq!((position(&index, byte), offset(&index, &at)), (at.clone(), Some(byte)), "{at:?}");
    }
    let whole = range(&index, (1, 8));
    assert_eq!(bytes(&index, &whole), Some((1, 8)));
}

#[test]
fn a_position_the_text_has_not_is_the_nearest_before_it() {
    let index = LineIndex::new("a😀b\nc");
    for (at, byte) in [
        (r#"{"line":0,"character":2}"#, 1),
        (r#"{"line":0,"character":90}"#, 6),
        (r#"{"line":7,"character":0}"#, 8),
        (r#"{"line":99999999999,"character":99999999999}"#, 8),
    ] {
        assert_eq!(offset(&index, &json(at)), Some(byte), "{at}");
    }
    assert_eq!(offset(&index, &json(r#"{"line":-1,"character":0}"#)), None);
}

#[test]
fn changes_are_made_one_after_another() {
    let document = Document { version: 1, text: "let x = 1;\nlet y = 😀;\n".into() };
    let changes = [change((0, 4), (0, 5), "total"), change((1, 8), (1, 10), "total"), change((2, 0), (2, 0), "// end")];
    let after = document.changed(2, &changes).expect("changes");
    assert_eq!(after, Document { version: 2, text: "let total = 1;\nlet y = total;\n// end".into() });
    let whole = after.changed(3, &[json(r#"{"text":"new"}"#), change((0, 3), (0, 3), "er")]);
    assert_eq!(whole.map(|d| d.text).as_deref(), Some("newer"));
}

#[test]
fn what_is_not_a_change_leaves_the_document() {
    let document = Document { version: 1, text: "ab".into() };
    for wrong in [json("{}"), change((0, 2), (0, 1), ""), json(r#"{"text":"x","range":{}}"#)] {
        assert_eq!(document.changed(2, &[wrong]), None);
    }
}

#[test]
fn documents_open_and_close_by_their_path() {
    let one = Document { version: 1, text: "1".into() };
    let open = Overlay::default().with("/a.ts", one.clone()).with("/b.ts", one.clone());
    assert_eq!(open.get("/a.ts"), Some(&one));
    let left = open.without("/a.ts");
    assert_eq!(left.iter().collect::<Vec<_>>(), [("/b.ts", &one)]);
    assert_eq!((open.iter().count(), left.get("/a.ts")), (2, None));
}
