use rt_toml::Source;
use rt_toml::parser::*;

#[track_caller]
fn t(input: &str, expected: &str) {
    dbg!(input);
    let mut actual = crate::EventResults::new(input);

    let doc = Source::new(input);
    let tokens = doc.lex().into_vec();
    parse_value(&tokens, &mut actual.events, &mut actual.errors);

    actual.validate(expected);
}

#[test]
fn value_empty() {
    t(
        "",
        include_str!("../snapshots/testsuite__parse_value__value_empty.txt"),
    );
}

#[test]
fn value_datetime() {
    t(
        "1979-05-27T00:32:00.999999",
        include_str!("../snapshots/testsuite__parse_value__value_datetime.txt"),
    );
}

#[test]
fn value_negative_integer() {
    t(
        "-239",
        include_str!("../snapshots/testsuite__parse_value__value_negative_integer.txt"),
    );
}

#[test]
fn value_float() {
    t(
        "1e200",
        include_str!("../snapshots/testsuite__parse_value__value_float.txt"),
    );
}

#[test]
fn value_integer_with_seps() {
    t(
        "9_224_617.445_991_228_313",
        include_str!("../snapshots/testsuite__parse_value__value_integer_with_seps.txt"),
    );
}

#[test]
fn value_ml_string_literal_single_line() {
    t(
        r"'''I [dw]on't need \d{2} apples'''",
        include_str!(
            "../snapshots/testsuite__parse_value__value_ml_string_literal_single_line.txt"
        ),
    );
}

#[test]
fn value_ml_string_literal_multiline() {
    t(
        r#"'''
The first newline is
trimmed in raw strings.
   All other whitespace
   is preserved.
'''"#,
        include_str!("../snapshots/testsuite__parse_value__value_ml_string_literal_multiline.txt"),
    );
}

#[test]
fn value_string_escaped_unicode() {
    t(
        r#""Jos\u00E9\n""#,
        include_str!("../snapshots/testsuite__parse_value__value_string_escaped_unicode.txt"),
    );
}

#[test]
fn value_string_escaped() {
    t(
        r#""\\\"\b/\f\n\r\t\u00E9\U000A0000""#,
        include_str!("../snapshots/testsuite__parse_value__value_string_escaped.txt"),
    );
}

#[test]
fn value_inline_table() {
    t(
        r#"{ hello = "world", a = 1}"#,
        include_str!("../snapshots/testsuite__parse_value__value_inline_table.txt"),
    );
}

#[test]
fn value_array() {
    t(
        r#"[ { x = 1, a = "2" }, {a = "a",b = "b",     c =    "c"} ]"#,
        include_str!("../snapshots/testsuite__parse_value__value_array.txt"),
    );
}

#[test]
fn array_empty() {
    t(
        r#"[]"#,
        include_str!("../snapshots/testsuite__parse_value__array_empty.txt"),
    );
}

#[test]
fn array_whitespace() {
    t(
        r#"[   ]"#,
        include_str!("../snapshots/testsuite__parse_value__array_whitespace.txt"),
    );
}

#[test]
fn array_integers_newlines() {
    t(
        r#"[
1, 2, 3
]"#,
        include_str!("../snapshots/testsuite__parse_value__array_integers_newlines.txt"),
    );
}

#[test]
fn array_integers_trailing_comment() {
    t(
        r#"[
1,
2, # this is ok
]"#,
        include_str!("../snapshots/testsuite__parse_value__array_integers_trailing_comment.txt"),
    );
}

#[test]
fn array_comments_only() {
    t(
        r#"[# comment
# comment2


]"#,
        include_str!("../snapshots/testsuite__parse_value__array_comments_only.txt"),
    );
}

#[test]
fn array_integers_surrounded_comment() {
    t(
        r#"[# comment
# comment2
    1

#sd
,
# comment3

]"#,
        include_str!("../snapshots/testsuite__parse_value__array_integers_surrounded_comment.txt"),
    );
}

#[test]
fn array_integer() {
    t(
        r#"[1]"#,
        include_str!("../snapshots/testsuite__parse_value__array_integer.txt"),
    );
}

#[test]
fn array_trailing_comma() {
    t(
        r#"[1,]"#,
        include_str!("../snapshots/testsuite__parse_value__array_trailing_comma.txt"),
    );
}

#[test]
fn array_string_types() {
    t(
        r#"[ "all", 'strings', """are the same""", '''type''']"#,
        include_str!("../snapshots/testsuite__parse_value__array_string_types.txt"),
    );
}

#[test]
fn array_integers_trailing_comma() {
    t(
        r#"[ 100, -2,]"#,
        include_str!("../snapshots/testsuite__parse_value__array_integers_trailing_comma.txt"),
    );
}

#[test]
fn array_integers() {
    t(
        r#"[1, 2, 3]"#,
        include_str!("../snapshots/testsuite__parse_value__array_integers.txt"),
    );
}

#[test]
fn array_floats() {
    t(
        r#"[1.1, 2.1, 3.1]"#,
        include_str!("../snapshots/testsuite__parse_value__array_floats.txt"),
    );
}

#[test]
fn array_strings() {
    t(
        r#"["a", "b", "c"]"#,
        include_str!("../snapshots/testsuite__parse_value__array_strings.txt"),
    );
}

#[test]
fn array_nested_same_type() {
    t(
        r#"[ [ 1, 2 ], [3, 4, 5] ]"#,
        include_str!("../snapshots/testsuite__parse_value__array_nested_same_type.txt"),
    );
}

#[test]
fn array_nested_multiple_types() {
    t(
        r#"[ [ 1, 2 ], ["a", "b", "c"] ]"#,
        include_str!("../snapshots/testsuite__parse_value__array_nested_multiple_types.txt"),
    );
}

#[test]
fn array_inline_table() {
    t(
        r#"[ { x = 1, a = "2" }, {a = "a",b = "b",     c =    "c"} ]"#,
        include_str!("../snapshots/testsuite__parse_value__array_inline_table.txt"),
    );
}

#[test]
fn array_no_close() {
    t(
        r#"["#,
        include_str!("../snapshots/testsuite__parse_value__array_no_close.txt"),
    );
}

#[test]
fn array_only_comma() {
    t(
        r#"[,]"#,
        include_str!("../snapshots/testsuite__parse_value__array_only_comma.txt"),
    );
}

#[test]
fn array_leading_comma() {
    t(
        r#"[,2]"#,
        include_str!("../snapshots/testsuite__parse_value__array_leading_comma.txt"),
    );
}

#[test]
fn array_extra_trailing_comma() {
    t(
        r#"[1e165,,]"#,
        include_str!("../snapshots/testsuite__parse_value__array_extra_trailing_comma.txt"),
    );
}

#[test]
fn datetime_offset_lower_t() {
    t(
        "1979-05-27t07:32:00Z",
        include_str!("../snapshots/testsuite__parse_value__datetime_offset_lower_t.txt"),
    );
}

#[test]
fn datetime_offset_space() {
    t(
        "1979-05-27 07:32:00Z",
        include_str!("../snapshots/testsuite__parse_value__datetime_offset_space.txt"),
    );
}

#[test]
fn datetime_offset_z() {
    t(
        "1979-05-27T07:32:00Z",
        include_str!("../snapshots/testsuite__parse_value__datetime_offset_z.txt"),
    );
}

#[test]
fn datetime_offset_lower_z() {
    t(
        "1979-05-27T07:32:00z",
        include_str!("../snapshots/testsuite__parse_value__datetime_offset_lower_z.txt"),
    );
}

#[test]
fn datetime_offset_hour() {
    t(
        "1979-05-27T00:32:00-07:00",
        include_str!("../snapshots/testsuite__parse_value__datetime_offset_hour.txt"),
    );
}

#[test]
fn datetime_offset_minutes() {
    t(
        "1979-05-27T00:32:00-00:36",
        include_str!("../snapshots/testsuite__parse_value__datetime_offset_minutes.txt"),
    );
}

#[test]
fn datetime_local() {
    t(
        "1979-05-27T07:32:00",
        include_str!("../snapshots/testsuite__parse_value__datetime_local.txt"),
    );
}

#[test]
fn datetime_local_fractional_seconds() {
    t(
        "1979-05-27T00:32:00.999999",
        include_str!("../snapshots/testsuite__parse_value__datetime_local_fractional_seconds.txt"),
    );
}

#[test]
fn datetime_local_fractional_seconds_truncated() {
    t(
        "1987-07-05T17:45:00.123456789012345Z",
        include_str!(
            "../snapshots/testsuite__parse_value__datetime_local_fractional_seconds_truncated.txt"
        ),
    );
}

#[test]
fn datetime_date() {
    t(
        "1979-05-27",
        include_str!("../snapshots/testsuite__parse_value__datetime_date.txt"),
    );
}

#[test]
fn datetime_time() {
    t(
        "07:32:00",
        include_str!("../snapshots/testsuite__parse_value__datetime_time.txt"),
    );
}

#[test]
fn datetime_time_fractional_seconds() {
    t(
        "00:32:00.999999",
        include_str!("../snapshots/testsuite__parse_value__datetime_time_fractional_seconds.txt"),
    );
}

#[test]
fn inline_table_empty() {
    t(
        r#"{}"#,
        include_str!("../snapshots/testsuite__parse_value__inline_table_empty.txt"),
    );
}

#[test]
fn inline_table_ws() {
    t(
        r#"{   }"#,
        include_str!("../snapshots/testsuite__parse_value__inline_table_ws.txt"),
    );
}

#[test]
fn inline_table_key_value() {
    t(
        r#"{a = 1e165}"#,
        include_str!("../snapshots/testsuite__parse_value__inline_table_key_value.txt"),
    );
}

#[test]
fn inline_table_multiple_key_values() {
    t(
        r#"{ hello = "world", a = 1}"#,
        include_str!("../snapshots/testsuite__parse_value__inline_table_multiple_key_values.txt"),
    );
}

#[test]
fn inline_table_dotted_key() {
    t(
        r#"{ hello.world = "a" }"#,
        include_str!("../snapshots/testsuite__parse_value__inline_table_dotted_key.txt"),
    );
}

#[test]
fn inline_table_only_comma() {
    t(
        r#"{,}"#,
        include_str!("../snapshots/testsuite__parse_value__inline_table_only_comma.txt"),
    );
}

#[test]
fn inline_table_leading_comma() {
    t(
        r#"{ , hello  = "a" }"#,
        include_str!("../snapshots/testsuite__parse_value__inline_table_leading_comma.txt"),
    );
}

#[test]
fn inline_table_trailing_comma() {
    t(
        r#"{ hello  = "a", }"#,
        include_str!("../snapshots/testsuite__parse_value__inline_table_trailing_comma.txt"),
    );
}

#[test]
fn inline_table_no_comma() {
    t(
        r#"{ hello = "a" world = "b" }"#,
        include_str!("../snapshots/testsuite__parse_value__inline_table_no_comma.txt"),
    );
}

#[test]
fn inline_table_no_eq() {
    t(
        r#"{ hello  "a" }"#,
        include_str!("../snapshots/testsuite__parse_value__inline_table_no_eq.txt"),
    );
}

#[test]
fn inline_table_no_close() {
    t(
        r#"{a = 1e165"#,
        include_str!("../snapshots/testsuite__parse_value__inline_table_no_close.txt"),
    );
}

#[test]
fn inline_table_repeated_key() {
    t(
        r#"{ hello = "world", a = 2, hello = 1}"#,
        include_str!("../snapshots/testsuite__parse_value__inline_table_repeated_key.txt"),
    );
}

#[test]
fn integer() {
    t(
        "42",
        include_str!("../snapshots/testsuite__parse_value__integer.txt"),
    );
}

#[test]
fn integer_positive() {
    t(
        "+99",
        include_str!("../snapshots/testsuite__parse_value__integer_positive.txt"),
    );
}

#[test]
fn integer_zero() {
    t(
        "0",
        include_str!("../snapshots/testsuite__parse_value__integer_zero.txt"),
    );
}

#[test]
fn integer_negative() {
    t(
        "-17",
        include_str!("../snapshots/testsuite__parse_value__integer_negative.txt"),
    );
}

#[test]
fn integer_one_sep() {
    t(
        "1_000",
        include_str!("../snapshots/testsuite__parse_value__integer_one_sep.txt"),
    );
}

#[test]
fn integer_multiple_seps() {
    t(
        "5_349_221",
        include_str!("../snapshots/testsuite__parse_value__integer_multiple_seps.txt"),
    );
}

#[test]
fn integer_every_other_sep() {
    t(
        "1_2_3_4_5",
        include_str!("../snapshots/testsuite__parse_value__integer_every_other_sep.txt"),
    );
}

#[test]
fn integer_neg_sep() {
    t(
        "-_1",
        include_str!("../snapshots/testsuite__parse_value__integer_neg_sep.txt"),
    );
}

#[test]
fn integer_pos_sep() {
    t(
        "+_1",
        include_str!("../snapshots/testsuite__parse_value__integer_pos_sep.txt"),
    );
}

#[test]
fn integer_leading_sep() {
    t(
        "_1",
        include_str!("../snapshots/testsuite__parse_value__integer_leading_sep.txt"),
    );
}

#[test]
fn integer_trailing_sep() {
    t(
        "1_",
        include_str!("../snapshots/testsuite__parse_value__integer_trailing_sep.txt"),
    );
}

#[test]
fn integer_hex() {
    t(
        "0xF",
        include_str!("../snapshots/testsuite__parse_value__integer_hex.txt"),
    );
}

#[test]
fn integer_hex_neg() {
    t(
        "0x-F",
        include_str!("../snapshots/testsuite__parse_value__integer_hex_neg.txt"),
    );
}

#[test]
fn integer_neg_hex() {
    t(
        "-0xF",
        include_str!("../snapshots/testsuite__parse_value__integer_neg_hex.txt"),
    );
}

#[test]
fn integer_oct_sep() {
    t(
        "0o0_755",
        include_str!("../snapshots/testsuite__parse_value__integer_oct_sep.txt"),
    );
}

#[test]
fn integer_bin_sep() {
    t(
        "0b1_0_1",
        include_str!("../snapshots/testsuite__parse_value__integer_bin_sep.txt"),
    );
}

#[test]
fn integer_i64_min() {
    t(
        &i64::MIN.to_string(),
        include_str!("../snapshots/testsuite__parse_value__integer_i64_min.txt"),
    );
}

#[test]
fn integer_i64_max() {
    t(
        &i64::MAX.to_string(),
        include_str!("../snapshots/testsuite__parse_value__integer_i64_max.txt"),
    );
}

#[test]
fn integer_exceed_i64() {
    t(
        "1000000000000000000000000000000000",
        include_str!("../snapshots/testsuite__parse_value__integer_exceed_i64.txt"),
    );
}

#[test]
fn float() {
    t(
        "3.1419",
        include_str!("../snapshots/testsuite__parse_value__float.txt"),
    );
}

#[test]
fn float_positive() {
    t(
        "+1.0",
        include_str!("../snapshots/testsuite__parse_value__float_positive.txt"),
    );
}

#[test]
fn float_negative() {
    t(
        "-0.01",
        include_str!("../snapshots/testsuite__parse_value__float_negative.txt"),
    );
}

#[test]
fn float_pos() {
    t(
        "1e6",
        include_str!("../snapshots/testsuite__parse_value__float_pos.txt"),
    );
}

#[test]
fn float_exp_positive() {
    t(
        "5e+22",
        include_str!("../snapshots/testsuite__parse_value__float_exp_positive.txt"),
    );
}

#[test]
fn float_exp_negative() {
    t(
        "6.626e-34",
        include_str!("../snapshots/testsuite__parse_value__float_exp_negative.txt"),
    );
}

#[test]
fn float_negative_exp_negative() {
    t(
        "-2E-2",
        include_str!("../snapshots/testsuite__parse_value__float_negative_exp_negative.txt"),
    );
}

#[test]
fn float_sep() {
    t(
        "9_224_617.445_991_228_313e1_000",
        include_str!("../snapshots/testsuite__parse_value__float_sep.txt"),
    );
}

#[test]
fn float_sep_bad() {
    t(
        "-_1_._0_e_-_1_",
        include_str!("../snapshots/testsuite__parse_value__float_sep_bad.txt"),
    );
}

#[test]
fn float_f64_min() {
    t(
        "-1.7976931348623157e+308",
        include_str!("../snapshots/testsuite__parse_value__float_f64_min.txt"),
    );
}

#[test]
fn float_f64_max() {
    t(
        "1.7976931348623157e+308",
        include_str!("../snapshots/testsuite__parse_value__float_f64_max.txt"),
    );
}

#[test]
fn float_nan() {
    t(
        "nan",
        include_str!("../snapshots/testsuite__parse_value__float_nan.txt"),
    );
}

#[test]
fn float_nan_positive() {
    t(
        "+nan",
        include_str!("../snapshots/testsuite__parse_value__float_nan_positive.txt"),
    );
}

#[test]
fn float_nan_negative() {
    t(
        "-nan",
        include_str!("../snapshots/testsuite__parse_value__float_nan_negative.txt"),
    );
}

#[test]
fn float_inf() {
    t(
        "inf",
        include_str!("../snapshots/testsuite__parse_value__float_inf.txt"),
    );
}

#[test]
fn float_inf_positive() {
    t(
        "+inf",
        include_str!("../snapshots/testsuite__parse_value__float_inf_positive.txt"),
    );
}

#[test]
fn float_inf_negative() {
    t(
        "-inf",
        include_str!("../snapshots/testsuite__parse_value__float_inf_negative.txt"),
    );
}

#[test]
fn float_exceed_f64() {
    t(
        "1e+400",
        include_str!("../snapshots/testsuite__parse_value__float_exceed_f64.txt"),
    );
}

#[test]
fn string_escaped() {
    t(
        r#""I'm a string. \"You can quote me\". Name\tJos\u00E9\nLocation\tSF. \U0002070E""#,
        include_str!("../snapshots/testsuite__parse_value__string_escaped.txt"),
    );
}

#[test]
fn string_escaped_escape() {
    t(
        r#""\e There is no escape! \e""#,
        include_str!("../snapshots/testsuite__parse_value__string_escaped_escape.txt"),
    );
}

#[test]
fn hex_escape() {
    t(
        r#""\x20 \x09 \x1b \x0d\x0a""#,
        include_str!("../snapshots/testsuite__parse_value__hex_escape.txt"),
    );
}

#[test]
fn string_ml_string_multiple_lines() {
    t(
        r#""""
Roses are red
Violets are blue""""#,
        include_str!("../snapshots/testsuite__parse_value__string_ml_string_multiple_lines.txt"),
    );
}

#[test]
fn string_confusing_quotes_1() {
    t(
        r#"""" \""" """"#,
        include_str!("../snapshots/testsuite__parse_value__string_confusing_quotes_1.txt"),
    );
}

#[test]
fn string_confusing_quotes_2() {
    t(
        r#"""" \\""""#,
        include_str!("../snapshots/testsuite__parse_value__string_confusing_quotes_2.txt"),
    );
}

#[test]
fn string_confusing_quotes_3() {
    t(
        r#""""  """#,
        include_str!("../snapshots/testsuite__parse_value__string_confusing_quotes_3.txt"),
    );
}

#[test]
fn string_confusing_quotes_4() {
    t(
        r#""""  \""""#,
        include_str!("../snapshots/testsuite__parse_value__string_confusing_quotes_4.txt"),
    );
}

#[test]
fn string() {
    t(
        r#""""
The quick brown \


  fox jumps over \
    the lazy dog.""""#,
        include_str!("../snapshots/testsuite__parse_value__string.txt"),
    );
}

#[test]
fn string_trailing_slash_1() {
    t(
        r#""""\
       """"#,
        include_str!("../snapshots/testsuite__parse_value__string_trailing_slash_1.txt"),
    );
}

#[test]
fn string_trailing_slash_2() {
    t(
        r#""""
\
  \
""""#,
        include_str!("../snapshots/testsuite__parse_value__string_trailing_slash_2.txt"),
    );
}

#[test]
fn string_trailing_slash_3() {
    t(
        r#""""\
       The quick brown \
       fox jumps over \
       the lazy dog.\
       """"#,
        include_str!("../snapshots/testsuite__parse_value__string_trailing_slash_3.txt"),
    );
}

#[test]
fn string_literal_path_1() {
    t(
        r"'C:\Users\nodejs\templates'",
        include_str!("../snapshots/testsuite__parse_value__string_literal_path_1.txt"),
    );
}

#[test]
fn string_literal_path_2() {
    t(
        r"'\\ServerX\admin$\system32\'",
        include_str!("../snapshots/testsuite__parse_value__string_literal_path_2.txt"),
    );
}

#[test]
fn string_literal_quotes() {
    t(
        r#"'Tom "Dubs" Preston-Werner'"#,
        include_str!("../snapshots/testsuite__parse_value__string_literal_quotes.txt"),
    );
}

#[test]
fn string_literal_escaped_1() {
    t(
        r"'<\i\c*\s*>'",
        include_str!("../snapshots/testsuite__parse_value__string_literal_escaped_1.txt"),
    );
}

#[test]
fn string_literal_escaped_2() {
    t(
        r"'''I [dw]on't need \d{2} apples'''",
        include_str!("../snapshots/testsuite__parse_value__string_literal_escaped_2.txt"),
    );
}

#[test]
fn string_literal_confusing_quotes() {
    t(
        r#"''''one_quote''''"#,
        include_str!("../snapshots/testsuite__parse_value__string_literal_confusing_quotes.txt"),
    );
}

#[test]
fn string_ml_string_literal_multiple_lines() {
    t(
        r#"'''
The first newline is
trimmed in raw strings.
   All other whitespace
   is preserved.
'''"#,
        include_str!(
            "../snapshots/testsuite__parse_value__string_ml_string_literal_multiple_lines.txt"
        ),
    );
}

#[test]
fn string_missing_opening() {
    t(
        r#"invalid url to tqdm-4.66.0-py3-none-any.whl""#,
        include_str!("../snapshots/testsuite__parse_value__string_missing_opening.txt"),
    );
}
