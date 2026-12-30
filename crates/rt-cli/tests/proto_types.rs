//! The schemas of Protocol Buffers that `rt check` refuses (027 FR-005).

#[path = "support/library.rs"]
mod library;

use library::checked;

const START: &str = r#"import { Bytes } from "rt:bytes";
import { protobuf } from "rt:encoding";
interface Line { name: string; count: i32 }
interface Order { id: i64; lines: Line[]; byName: [string, Line][]; first?: Line; note?: string; data: Bytes; state: number }
"#;

const FIELDS: &str = "int64 id = 1; repeated Line lines = 2; map<string, Line> by_name = 3; Line first = 4; \
    optional string note = 5; bytes data = 6; State state = 7;";
const OTHERS: &str = "message Line { string name = 1; int32 count = 2; } enum State { NONE = 0; }";

/// What `rt check` says of a schema whose message `Order` has `fields`, for the type `ty`.
fn found(ty: &str, fields: &str, others: &str) -> (Vec<&'static str>, String) {
    let schema = format!("syntax = \"proto3\"; message Order {{ {fields} }} {others}");
    let source =
        format!("{START}export const orders = protobuf.schema<{ty}>(`{schema}`);\nexport type Used = Order;\n");
    checked(&[("src/main.ts".to_owned(), source)])
}

#[test]
fn a_type_with_the_fields_of_its_message_is_right() {
    let (codes, shown) = found("Order", FIELDS, OTHERS);
    assert!(codes.is_empty(), "{shown}");
}

#[test]
fn a_type_that_is_not_its_message_is_reported() {
    let cases = [
        (FIELDS.replace("int64 id", "string id"), "`id` of `Order` is `i64`, which is not the type of its field"),
        (FIELDS.replace("Line first = 4;", ""), "`Order` has no field for the property `first` of `Order`"),
        (format!("{FIELDS} bool paid = 8;"), "`Order` has no property for the field `paid` of `Order`"),
        (
            FIELDS.replace("int64 id", "optional int64 id"),
            "`id` of `Order` is not optional, and the field may have no value",
        ),
        (
            FIELDS.replace("repeated Line", "Line"),
            "`lines` of `Order` is not optional, and the field may have no value",
        ),
        (
            FIELDS.replace("map<string", "map<int32"),
            "`byName` of `Order` is `[string, Line][]`, which is not the type of its field",
        ),
        (
            FIELDS.replace("bytes data", "string data"),
            "`data` of `Order` is `Bytes`, which is not the type of its field",
        ),
        (FIELDS.replace("int64 id = 1", "int64 id = 0"), "a field has a number from 1 to 536870911"),
    ];
    for (fields, message) in cases {
        let (codes, shown) = found("Order", &fields, OTHERS);
        assert_eq!(codes, ["encoding::proto"], "{fields}\n{shown}");
        assert!(shown.contains(message), "no `{message}` in\n{shown}");
    }
}

#[test]
fn an_error_of_the_text_is_at_its_place() {
    let (_, shown) = found("Order", "int64 id = 0;", OTHERS);
    let line = "export const orders = protobuf.schema<Order>(`syntax = \"proto3\"; message Order { int64 id = ";
    assert!(shown.contains(&format!("src/main.ts:5:{}\n", line.len() + 1)), "{shown}");
}

#[test]
fn a_message_is_the_one_with_the_name_of_its_type() {
    let others = format!("{OTHERS} message Other {{ string note = 1; }}");
    let (codes, shown) = found("{ label: string }", FIELDS, &others);
    assert_eq!(codes, ["encoding::proto"], "{shown}");
    assert!(shown.contains("the schema has no message"), "{shown}");
}

#[test]
fn a_text_that_is_not_known_is_reported() {
    let source = format!("{START}export const read = (text: string) => protobuf.schema<Order>(text);\n");
    let (codes, shown) = checked(&[("src/main.ts".to_owned(), source)]);
    assert_eq!(codes, ["encoding::proto"], "{shown}");
    assert!(shown.contains("the text of the schema is not known when the program is checked"), "{shown}");
}

#[test]
fn a_text_that_the_build_reads_is_not_reported() {
    let texts = ["comptime(() => `syntax = ${1}`)", "text"];
    for text in texts {
        let source = format!(
            "{START}const text = comptime(() => `syntax = ${{1}}`);\n\
             export const orders = protobuf.schema<Order>({text});\nexport const shown = text;\n"
        );
        let (codes, shown) = checked(&[("src/main.ts".to_owned(), source)]);
        assert!(codes.is_empty(), "{text}\n{shown}");
    }
}
