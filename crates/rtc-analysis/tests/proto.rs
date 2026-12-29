//! The reader of `.proto` files (027 T006): the language of proto3 and what it refuses, each at its place.

use rtc_analysis::proto::{Kind, Label, Schema, parse};

const SHOP: &str = r#"
// A comment.
syntax = "proto3";
package shop.v1;
option java_package = "com.example";

/* The state
   of an order. */
enum State {
  option allow_alias = true;
  STATE_UNKNOWN = 0;
  STATE_PAID = 1 [deprecated = true];
  STATE_SETTLED = 1;
  STATE_LOST = -1;
  reserved 5, 8 to 10, 20 to max;
  reserved "STATE_OLD";
}

message Order {
  message Line {
    string name = 1;
    sint64 amount = 0x2;
  }
  enum Kind { KIND_NONE = 0; }
  int64 id = 1 [json_name = "ID", (custom).field = { a: 1, b: [2] }];
  optional string note = 2;
  repeated Line lines = 3;
  repeated fixed32 codes = 4 [packed = false];
  repeated double rates = 5;
  map<string, Line> by_name = 6;
  oneof payment {
    option (rule) = "one";
    string card = 7;
    .shop.v1.Order.Line cash = 010;
  }
  State state = 9;
  Kind kind = 11;
  v1.Order parent = 12;
  bytes data = 13;;
  reserved 14 to 16, 100;
  reserved "old", 'older';
}

service Shop {
  rpc Get (Order) returns (stream Order) { option idempotent = true; }
}
"#;

fn shop() -> Schema {
    parse(SHOP).expect("a schema")
}

#[test]
fn a_file_gives_its_messages_and_its_enums_with_their_whole_names() {
    let schema = shop();
    let messages: Vec<&str> = schema.messages.iter().map(|message| message.name.as_str()).collect();
    assert_eq!(messages, ["shop.v1.Order", "shop.v1.Order.Line"]);
    let enums: Vec<&str> = schema.enums.iter().map(|found| found.name.as_str()).collect();
    assert_eq!(enums, ["shop.v1.State", "shop.v1.Order.Kind"]);
    let values: Vec<(&str, i32)> = schema.enums[0].values.iter().map(|(name, value)| (name.as_str(), *value)).collect();
    assert_eq!(values, [("STATE_UNKNOWN", 0), ("STATE_PAID", 1), ("STATE_SETTLED", 1), ("STATE_LOST", -1)]);
}

#[test]
fn a_field_has_its_number_its_type_and_its_label() {
    let schema = shop();
    let order = &schema.messages[0];
    let field = |name: &str| order.fields.iter().find(|field| field.name == name).expect("a field");
    let (line, state, kind) = (Kind::Message(1), Kind::Enum(0), Kind::Enum(1));
    let expected = [
        ("id", 1, Label::One, Kind::Int64),
        ("note", 2, Label::Optional, Kind::String),
        ("lines", 3, Label::Repeated { packed: false }, line.clone()),
        ("codes", 4, Label::Repeated { packed: false }, Kind::Fixed32),
        ("rates", 5, Label::Repeated { packed: true }, Kind::Double),
        ("by_name", 6, Label::One, Kind::Map(Box::new(Kind::String), Box::new(line.clone()))),
        ("card", 7, Label::OneOf(0), Kind::String),
        ("cash", 8, Label::OneOf(0), line),
        ("state", 9, Label::One, state),
        ("kind", 11, Label::One, kind),
        ("parent", 12, Label::One, Kind::Message(0)),
        ("data", 13, Label::One, Kind::Bytes),
    ];
    for (name, number, label, kind) in expected {
        let found = field(name);
        assert_eq!((found.number, &found.label, &found.kind), (number, &label, &kind), "{name}");
    }
    assert_eq!(order.fields.len(), 12);
    assert_eq!(order.one_ofs, ["payment"]);
    assert_eq!(field("id").json_name, "ID");
    assert_eq!(field("by_name").json_name, "byName");
    assert_eq!(schema.messages[1].fields[1].number, 2);
}

#[test]
fn a_type_is_looked_for_from_the_innermost_message_out() {
    let text = r#"syntax = "proto3";
message A { message B { int32 x = 1; } B b = 1; C.B other = 2; }
message B { int32 y = 1; }
message C { message B { A.B b = 1; } B b = 1; }"#;
    let schema = parse(text).expect("a schema");
    let index = |name: &str| schema.messages.iter().position(|message| message.name == name).expect("a message");
    let kind = |of: &str, at: usize| schema.messages[index(of)].fields[at].kind.clone();
    assert_eq!(kind("A", 0), Kind::Message(index("A.B")));
    assert_eq!(kind("A", 1), Kind::Message(index("C.B")));
    assert_eq!(kind("C.B", 0), Kind::Message(index("A.B")));
    assert_eq!(kind("C", 0), Kind::Message(index("C.B")));
}

/// What the message with `body` is refused for, and the text at the place that the error names.
fn refused(body: &str) -> (String, String) {
    let text = format!("syntax = \"proto3\";\n{body}");
    let error = parse(&text).expect_err(body);
    (error.message, text[error.at..].chars().take(6).collect())
}

#[test]
fn a_file_that_is_no_proto3_is_refused_at_the_place_of_the_error() {
    let cases = [
        ("message A { int32 a = 0; }", "a field has a number from 1 to 536870911", "0; }"),
        ("message A { int32 a = 536870912; }", "a field has a number from 1 to 536870911", "536870"),
        (
            "message A { int32 a = 19500; }",
            "the numbers from 19000 to 19999 are reserved by Protocol Buffers",
            "19500;",
        ),
        ("message A { int32 a = 1; int32 b = 1; }", "the number 1 is the one of `a` too", "1; }"),
        ("message A { int32 a = 1; int32 a = 2; }", "there is another `a` here", "a = 2;"),
        ("message A { int32 a_b = 1; int32 aB = 2; }", "`aB` and `a_b` have the same name in JSON", "aB = 2"),
        ("message A { reserved 2 to 4; int32 a = 3; }", "the number 3 is reserved", "3; }"),
        ("message A { reserved \"a\"; int32 a = 3; }", "the name `a` is reserved", "a = 3;"),
        ("message A { Missing a = 1; }", "there is no type `Missing`", "Missin"),
        ("message A { required int32 a = 1; }", "proto3 has no `required` fields", "requir"),
        ("message A { group B = 1 {} }", "proto3 has no groups", "group "),
        ("message A { extensions 4; }", "proto3 has no extensions", "extens"),
        ("message A { int32 a = 1 [default = 2]; }", "proto3 has no default values", "defaul"),
        ("message A { map<double, int32> a = 1; }", "a key is an integer, a boolean or a string", "double"),
        ("message A { map<string, map<string, int32>> a = 1; }", "the values of a map are no maps", "map<st"),
        ("message A { repeated map<string, int32> a = 1; }", "a map has no label", "map<st"),
        ("message A { oneof b { repeated int32 a = 1; } }", "a field of a `oneof` has no label", "repeat"),
        ("message A { oneof b { } }", "a `oneof` has at least one field", "b { } "),
        ("message A { repeated string a = 1 [packed = true]; }", "only numbers and booleans can be packed", "packed"),
        ("enum E { }", "an enum has at least one value", "E { }"),
        ("enum E { A = 1; }", "the first value of an enum is 0", "1; }"),
        ("enum E { A = 0; B = 0; }", "the number 0 is the one of `A` too", "0; }"),
        ("enum E { A = 2147483648; }", "this number does not fit in 32 bits", "214748"),
        ("enum E { A = 0; } enum F { A = 0; }", "there is another `A` here", "A = 0;"),
        ("import \"other.proto\";", "a schema is one file, without imports", "import"),
        ("message A { int32 a = 1 }", "expected `;`", "}"),
        ("message A { int32 a = 1;", "expected `}`", ""),
        ("message A { string a = \"1\"; }", "expected a number", "\"1\"; }"),
        ("message 1 { }", "expected a name", "1 { }"),
        ("nonsense", "expected a declaration", "nonsen"),
        ("option a = \"b", "this text has no end", "\"b"),
        ("/* open", "this comment has no end", "/* ope"),
        ("message A { int32 a = 09; }", "this is no number", "09; }"),
        ("message A { int32 a = 1; } $", "this character has no meaning here", "$"),
        ("syntax = \"proto3\";", "the syntax is written once, before anything else", "syntax"),
        ("package a; package b;", "there is another package", "packag"),
    ];
    for (body, message, place) in cases {
        assert_eq!(refused(body), (message.to_owned(), place.to_owned()), "{body}");
    }
}

#[test]
fn a_file_says_that_it_is_proto3() {
    for text in ["", "message A { }", "syntax = \"proto2\";", "edition = \"2023\";"] {
        assert_eq!(parse(text).expect_err(text).message, "a schema starts with `syntax = \"proto3\";`", "{text}");
    }
}

#[test]
fn messages_inside_messages_have_a_limit() {
    let deep = |levels: usize| {
        let open: String = (0..levels).map(|at| format!("message M{at} {{ ")).collect();
        format!("syntax = \"proto3\"; {open}{}", "}".repeat(levels))
    };
    assert_eq!(parse(&deep(32)).expect("a schema").messages.len(), 32);
    assert_eq!(parse(&deep(33)).expect_err("too deep").message, "there are more than 32 messages inside each other");
}

#[test]
fn the_text_of_the_program_has_the_fields_by_their_numbers() {
    let schema = shop();
    assert_eq!(schema.message_of("Line"), Some(1));
    assert_eq!(schema.message_of("Other"), Some(0), "the only one that is in no other");
    let expected = "0\n1 one int64 ID\n2 optional string note\n3 list message:1 lines\n4 list fixed32 codes\n\
        5 packed double rates\n6 one map:string:message:1 byName\n7 of0 string card\n8 of0 message:1 cash\n\
        9 one int32 state\n11 one int32 kind\n12 one message:0 parent\n13 one bytes data\n\n\
        1 one string name\n2 one sint64 amount\n\n";
    assert_eq!(schema.described(0), expected);
}

#[test]
fn a_file_with_several_messages_needs_the_name_of_one() {
    let two = parse("syntax = \"proto3\"; message A { message C {} } message B { message C {} }").expect("a schema");
    let found = ["A", "B", "C", "D"].map(|name| two.message_of(name));
    assert_eq!(found, [Some(0), Some(2), None, None]);
}
