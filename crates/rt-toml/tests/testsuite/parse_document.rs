use rt_toml::Source;
use rt_toml::parser::*;

#[track_caller]
fn t(input: &str, expected: &str) {
    dbg!(input);
    let mut actual = crate::EventResults::new(input);

    let doc = Source::new(input);
    let tokens = doc.lex().into_vec();
    parse_document(&tokens, &mut actual.events, &mut actual.errors);

    actual.validate(expected);
}

#[track_caller]
fn t_recurse(input: &str, max_depth: u32, expected: &str) {
    dbg!(input);
    let mut actual = crate::EventResults::new(input);

    let doc = Source::new(input);
    let tokens = doc.lex().into_vec();
    let mut recursion = RecursionGuard::new(&mut actual.events, max_depth);
    parse_document(&tokens, &mut recursion, &mut actual.errors);

    actual.validate(expected);
}

#[test]
fn document_empty() {
    t(
        "",
        include_str!("../snapshots/testsuite__parse_document__document_empty.txt"),
    );
}

#[test]
fn document_ws() {
    t(
        r#"  "#,
        include_str!("../snapshots/testsuite__parse_document__document_ws.txt"),
    );
}

#[test]
fn document_key_string() {
    t(
        r#"hello.world = "a"
"#,
        include_str!("../snapshots/testsuite__parse_document__document_key_string.txt"),
    );
}

#[test]
fn document_key_string_comment() {
    t(
        r#" hello = 'darkness' # my old friend
"#,
        include_str!("../snapshots/testsuite__parse_document__document_key_string_comment.txt"),
    );
}

#[test]
fn document_key_ws() {
    t(
        r#" hello . darkness . my = 'old friend'
"#,
        include_str!("../snapshots/testsuite__parse_document__document_key_ws.txt"),
    );
}

#[test]
fn document_table() {
    t(
        r#"[parent . child]
key = "value"
"#,
        include_str!("../snapshots/testsuite__parse_document__document_table.txt"),
    );
}

#[test]
fn document_table_missing_key() {
    t(
        r#"[]
key = "value"
"#,
        include_str!("../snapshots/testsuite__parse_document__document_table_missing_key.txt"),
    );
}

#[test]
fn document_table_dot() {
    t(
        r#"[ . ]
key = "value"
"#,
        include_str!("../snapshots/testsuite__parse_document__document_table_dot.txt"),
    );
}

#[test]
fn document_table_dot_dot() {
    t(
        r#"[ . . ]
key = "value"
"#,
        include_str!("../snapshots/testsuite__parse_document__document_table_dot_dot.txt"),
    );
}

#[test]
fn document_table_dot_key() {
    t(
        r#"[ . table ]
key = "value"
"#,
        include_str!("../snapshots/testsuite__parse_document__document_table_dot_key.txt"),
    );
}

#[test]
fn document_table_dot_dot_key() {
    t(
        r#"[ . table ]
key = "value"
"#,
        include_str!("../snapshots/testsuite__parse_document__document_table_dot_dot_key.txt"),
    );
}

#[test]
fn document_table_key_dot() {
    t(
        r#"[ table . ]
key = "value"
"#,
        include_str!("../snapshots/testsuite__parse_document__document_table_key_dot.txt"),
    );
}

#[test]
fn document_table_key_dot_dot() {
    t(
        r#"[ table . . ]
key = "value"
"#,
        include_str!("../snapshots/testsuite__parse_document__document_table_key_dot_dot.txt"),
    );
}

#[test]
fn document_table_key_dot_dot_key() {
    t(
        r#"[ table . . table ]
key = "value"
"#,
        include_str!("../snapshots/testsuite__parse_document__document_table_key_dot_dot_key.txt"),
    );
}

#[test]
fn document_missing_key() {
    t(
        r#"
 = "value"
"#,
        include_str!("../snapshots/testsuite__parse_document__document_missing_key.txt"),
    );
}

#[test]
fn document_dot() {
    t(
        r#"
 . = "value"
"#,
        include_str!("../snapshots/testsuite__parse_document__document_dot.txt"),
    );
}

#[test]
fn document_dot_dot() {
    t(
        r#"
 . . = "value"
"#,
        include_str!("../snapshots/testsuite__parse_document__document_dot_dot.txt"),
    );
}

#[test]
fn document_dot_key() {
    t(
        r#"
 . key = "value"
"#,
        include_str!("../snapshots/testsuite__parse_document__document_dot_key.txt"),
    );
}

#[test]
fn document_dot_dot_key() {
    t(
        r#"
 . . key = "value"
"#,
        include_str!("../snapshots/testsuite__parse_document__document_dot_dot_key.txt"),
    );
}

#[test]
fn document_key_dot() {
    t(
        r#"
key . = "value"
"#,
        include_str!("../snapshots/testsuite__parse_document__document_key_dot.txt"),
    );
}

#[test]
fn document_key_dot_dot() {
    t(
        r#"
key . . = "value"
"#,
        include_str!("../snapshots/testsuite__parse_document__document_key_dot_dot.txt"),
    );
}

#[test]
fn document_key_dot_dot_key() {
    t(
        r#"
key . . key = "value"
"#,
        include_str!("../snapshots/testsuite__parse_document__document_key_dot_dot_key.txt"),
    );
}

#[test]
fn document_inline_table_missing_key() {
    t(
        r#"
parent = { = "value" }
"#,
        include_str!(
            "../snapshots/testsuite__parse_document__document_inline_table_missing_key.txt"
        ),
    );
}

#[test]
fn document_inline_table_dot() {
    t(
        r#"
parent = { . = "value" }
"#,
        include_str!("../snapshots/testsuite__parse_document__document_inline_table_dot.txt"),
    );
}

#[test]
fn document_inline_table_dot_dot() {
    t(
        r#"
parent = { . . = "value" }
"#,
        include_str!("../snapshots/testsuite__parse_document__document_inline_table_dot_dot.txt"),
    );
}

#[test]
fn document_inline_table_dot_key() {
    t(
        r#"
parent = { . key = "value" }
"#,
        include_str!("../snapshots/testsuite__parse_document__document_inline_table_dot_key.txt"),
    );
}

#[test]
fn document_inline_table_dot_dot_key() {
    t(
        r#"
parent = { . . key = "value" }
"#,
        include_str!(
            "../snapshots/testsuite__parse_document__document_inline_table_dot_dot_key.txt"
        ),
    );
}

#[test]
fn document_inline_table_key_dot() {
    t(
        r#"
parent = { key . = "value" }
"#,
        include_str!("../snapshots/testsuite__parse_document__document_inline_table_key_dot.txt"),
    );
}

#[test]
fn document_inline_table_key_dot_dot() {
    t(
        r#"
parent = { key . . = "value" }
"#,
        include_str!(
            "../snapshots/testsuite__parse_document__document_inline_table_key_dot_dot.txt"
        ),
    );
}

#[test]
fn document_inline_table_key_dot_dot_key() {
    t(
        r#"
parent = { key . . key = "value" }
"#,
        include_str!(
            "../snapshots/testsuite__parse_document__document_inline_table_key_dot_dot_key.txt"
        ),
    );
}

#[test]
fn document_key_datetime() {
    t(
        r#"foo = 1979-05-27 # Comment
"#,
        include_str!("../snapshots/testsuite__parse_document__document_key_datetime.txt"),
    );
}

#[test]
fn document_bom() {
    t(
        "\u{FEFF}
[package]
name = \"foo\"
version = \"0.0.1\"
authors = []
",
        include_str!("../snapshots/testsuite__parse_document__document_bom.txt"),
    );
}

#[test]
fn document_complex() {
    t(
        r#"
# This is a TOML document.

title = "TOML Example"

    [owner]
    name = "Tom Preston-Werner"
    dob = 1979-05-27T07:32:00-08:00 # First class dates

    [database]
    server = "192.168.1.1"
    ports = [ 8001, 8001, 8002 ]
    connection_max = 5000
    enabled = true

    [servers]

    # Indentation (tabs and/or spaces) is allowed but not required
[servers.alpha]
    ip = "10.0.0.1"
    dc = "eqdc10"

    [servers.beta]
    ip = "10.0.0.2"
    dc = "eqdc10"

    [clients]
    data = [ ["gamma", "delta"], [1, 2] ]

    # Line breaks are OK when inside arrays
hosts = [
    "alpha",
    "omega"
]

   'some.weird .stuff'   =  """
                         like
                         that
                      #   """ # this broke my syntax highlighting
   " also. like " = '''
that
'''
   double = 2e39 # this number looks familiar
# trailing comment"#,
        include_str!("../snapshots/testsuite__parse_document__document_complex.txt"),
    );
}

#[test]
fn document_invalid() {
    t(
        r#" hello = 'darkness' # my old friend
$"#,
        include_str!("../snapshots/testsuite__parse_document__document_invalid.txt"),
    );
}

#[test]
fn document_invalid_comment() {
    t(
        " hello = 'darkness' # my old\0 friend
",
        include_str!("../snapshots/testsuite__parse_document__document_invalid_comment.txt"),
    );
}

#[test]
fn document_invalid_cr() {
    t(
        " hello = 'darkness' # my old friend\r",
        include_str!("../snapshots/testsuite__parse_document__document_invalid_cr.txt"),
    );
}

#[test]
fn inline_table_within_recursion_limit() {
    t_recurse(
        "
key = { a = { b = 1 } }
after = [10]
",
        2,
        include_str!(
            "../snapshots/testsuite__parse_document__inline_table_within_recursion_limit.txt"
        ),
    );
}

#[test]
fn inline_table_outside_recursion_limit() {
    t_recurse(
        "
key = { a = { b = { c = { d = 1 } } } }
after = [10]
",
        2,
        include_str!(
            "../snapshots/testsuite__parse_document__inline_table_outside_recursion_limit.txt"
        ),
    );
}

#[test]
fn array_within_recursion_limit() {
    t_recurse(
        "
key = [[1]]
after = [10]
",
        2,
        include_str!("../snapshots/testsuite__parse_document__array_within_recursion_limit.txt"),
    );
}

#[test]
fn array_outside_recursion_limit() {
    t_recurse(
        "
key = [[[[1]]]]
after = [10]
",
        2,
        include_str!("../snapshots/testsuite__parse_document__array_outside_recursion_limit.txt"),
    );
}

#[test]
fn array_and_inline_table_within_recursion_limit() {
    t_recurse(
        "
key = [{ a = 1 }]
after = [10]
",
        2,
        include_str!(
            "../snapshots/testsuite__parse_document__array_and_inline_table_within_recursion_limit.txt"
        ),
    );
}

#[test]
fn array_and_inline_table_outside_recursion_limit() {
    t_recurse(
        "
key = [{ a = [{ b = [{ c = 1 }] }] }]
after = [10]
",
        2,
        include_str!(
            "../snapshots/testsuite__parse_document__array_and_inline_table_outside_recursion_limit.txt"
        ),
    );
}

#[test]
fn hex_with_spaces() {
    t(
        "
v=0x _
",
        include_str!("../snapshots/testsuite__parse_document__hex_with_spaces.txt"),
    );
}

#[test]
fn hex_with_bad_chars() {
    t(
        "
v=0xz_
",
        include_str!("../snapshots/testsuite__parse_document__hex_with_bad_chars.txt"),
    );
}

#[test]
fn float_with_bad_underscore() {
    t(
        "
v=1_.2
",
        include_str!("../snapshots/testsuite__parse_document__float_with_bad_underscore.txt"),
    );
}

#[test]
fn many_extra_equals() {
    // Regression test: a long run of `=` does not cause stack overflow.
    let equals = "=".repeat(5_000);
    let input = format!("v{equals}1\n");

    let mut actual = crate::EventResults::new(&input);
    let doc = Source::new(&input);
    let tokens = doc.lex().into_vec();
    parse_document(&tokens, &mut actual.events, &mut actual.errors);

    assert!(!actual.errors.is_empty());
}
