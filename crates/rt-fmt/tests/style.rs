//! The style, by example: each file on the left becomes the one on the right, which stays as it is.

use rt_fmt::{Failure, FileKind, format};

fn gives(kind: FileKind, before: &str, after: &str) {
    let once = format(before, kind).expect("it parses");
    assert_eq!(once, after, "\n--- got\n{once}\n--- expected\n{after}");
    assert_eq!(format(after, kind).as_deref(), Ok(after));
}

fn ts(before: &str, after: &str) {
    gives(FileKind::Ts, before, after);
}

#[test]
fn quotes_semicolons_and_indentation() {
    ts("const a = 'x'\nif(a){\n\tf( a )\n}", "const a = \"x\";\nif (a) {\n  f(a);\n}\n");
    ts("let a = 1, b\nlet c, d", "let a = 1,\n  b;\nlet c, d;\n");
    ts("for(await using a=f();a.n;)g()", "for (await using a = f(); a.n;) g();\n");
}

#[test]
fn blank_lines_are_kept_one_at_a_time() {
    ts("\n\na;\n\n\n\nb;\nc;\n\n", "a;\n\nb;\nc;\n");
    ts("function f() {\n\n  a;\n\n}", "function f() {\n  a;\n}\n");
    ts("", "");
    ts("// only\n", "// only\n");
}

#[test]
fn imports_are_sorted_in_four_groups() {
    ts(
        "import { z } from './z'\nimport { b } from 'pkg'\nimport { a } from 'rt:log'\nimport { c } from 'crate:c'\n\nimport { d } from '../d'\nf(a)",
        "import { a } from \"rt:log\";\n\nimport { c } from \"crate:c\";\n\nimport { b } from \"pkg\";\n\nimport { d } from \"../d\";\nimport { z } from \"./z\";\nf(a);\n",
    );
    ts(
        "// The licence.\n\n// About b.\nimport b from 'b' // same line\nimport a from 'a'\n",
        "// The licence.\n\nimport a from \"a\";\n// About b.\nimport b from \"b\"; // same line\n",
    );
    ts(
        "import b from 'b';\nimport './effect';\nimport a from 'a';\n",
        "import b from \"b\";\nimport \"./effect\";\nimport a from \"a\";\n",
    );
}

#[test]
fn lists_that_do_not_fit_get_a_line_each_and_a_trailing_comma() {
    let (a, b, c) = ("a".repeat(35), "b".repeat(35), "c".repeat(35));
    ts(&format!("f({a}, {b}, {c})"), &format!("f(\n  {a},\n  {b},\n  {c},\n);\n"));
    ts(&format!("const x = [{a}, {b}, {c}]"), &format!("const x = [\n  {a},\n  {b},\n  {c},\n];\n"));
    ts(
        &format!("function f({a}: T, ...{b}: U[]): {c} {{}}"),
        &format!("function f(\n  {a}: T,\n  ...{b}: U[]\n): {c} {{}}\n"),
    );
    ts("f(a, b,)", "f(a, b);\n");
}

#[test]
fn the_line_breaks_of_the_source_do_not_matter() {
    ts("const a = {b: 1, c}", "const a = { b: 1, c };\n");
    ts("const a = {\n b: 1, c}", "const a = { b: 1, c };\n");
    ts("type A = {b: number,\n c?: string}", "type A = { b: number; c?: string };\n");
}

#[test]
fn a_last_function_or_object_stays_on_the_line_of_the_call() {
    ts("test('a', async()=>{ await f() })", "test(\"a\", async () => {\n  await f();\n});\n");
    let long = "b".repeat(90);
    ts(&format!("f(a, {{ {long} }})"), &format!("f(a, {{\n  {long},\n}});\n"));
    ts("const f = x=>x+1", "const f = (x) => x + 1;\n");
}

#[test]
fn a_chain_of_three_calls_breaks_at_its_dots() {
    ts("a.b(1).c(2).d(3)", "a.b(1).c(2).d(3);\n");
    let long = "x".repeat(40);
    ts(
        &format!("const r = items.filter({long}).map({long}).join('')"),
        &format!("const r = items\n  .filter({long})\n  .map({long})\n  .join(\"\");\n"),
    );
}

#[test]
fn operators_end_the_lines_they_break() {
    let (a, b) = ("a".repeat(60), "b".repeat(60));
    ts(&format!("if ({a} && {b}) c()"), &format!("if (\n  {a} &&\n  {b}\n) c();\n"));
    ts(&format!("x = {a} + {b}"), &format!("x =\n  {a} +\n  {b};\n"));
    ts(&format!("x = c ? {a} : {b}"), &format!("x = c\n  ? {a}\n  : {b};\n"));
}

#[test]
fn a_long_string_is_never_split() {
    let long = "s".repeat(200);
    ts(&format!("f('{long}')"), &format!("f(\n  \"{long}\",\n);\n"));
}

#[test]
fn comments_stay_where_they_are() {
    ts(
        "a // one\n/* two */ b\nf(/* three */ c, d /* four */)",
        "a; // one\n/* two */ b;\nf(/* three */ c, d /* four */);\n",
    );
    ts("f(a, // one\n  b\n  // two\n)", "f(\n  a, // one\n  b,\n  // two\n);\n");
    ts("function f() {\n// inside\n}", "function f() {\n  // inside\n}\n");
    ts("class A {\n    /**\n     * One.\n     */\n    b = 1\n}", "class A {\n  /**\n   * One.\n   */\n  b = 1;\n}\n");
    ts("if (a) {\n  b;\n}\n// else\nelse {\n  c;\n}", "if (a) {\n  b;\n}\n// else\nelse {\n  c;\n}\n");
}

#[test]
fn declarations_of_types_and_classes() {
    ts(
        "export enum E { A=1, B }\ninterface I<T> extends J { a(): void, readonly b: T }",
        "export enum E {\n  A = 1,\n  B,\n}\ninterface I<T> extends J {\n  a(): void;\n  readonly b: T;\n}\n",
    );
    ts(
        "abstract class A<T> extends B<T> implements C {\n private static readonly x: number = 1\n #y\n constructor(private a: string) { super() }\n get z() { return 1 }\n}",
        "abstract class A<T> extends B<T> implements C {\n  private static readonly x: number = 1;\n  #y;\n  constructor(private a: string) {\n    super();\n  }\n  get z() {\n    return 1;\n  }\n}\n",
    );
    let long = "L".repeat(50);
    ts(&format!("type A = {long} | {long}"), &format!("type A =\n  | {long}\n  | {long};\n"));
}

#[test]
fn elements_are_indented_and_their_text_keeps_its_meaning() {
    gives(
        FileKind::Tsx,
        "const a = (<div class='x'>\n<b>one {two}</b> three\n   four\n</div>)",
        "const a = (<div class=\"x\"><b>one {two}</b> three four</div>);\n",
    );
    let long = "word ".repeat(20);
    gives(
        FileKind::Tsx,
        &format!("const a = (<p id='{}'>{long}{{a}} <b/><i/></p>)", "x".repeat(60)),
        &format!(
            "const a = (\n  <p id=\"{}\">\n    {}\n    word {{a}} <b />\n    <i />\n  </p>\n);\n",
            "x".repeat(60),
            "word ".repeat(19).trim_end()
        ),
    );
    gives(FileKind::Tsx, "const f = <T,>(a: T) => <b/>", "const f = <T,>(a: T) => <b />;\n");
}

#[test]
fn a_file_with_syntax_errors_is_left_as_it_is() {
    let Err(Failure::Syntax(errors)) = format("const = 1", FileKind::Ts) else { panic!("it does not parse") };
    assert_eq!(errors[0].start, 6);
}

#[test]
fn line_ends_and_the_first_line_of_a_script() {
    ts("#!/usr/bin/env rt\r\na;\r\n\r\n`x\r\ny`", "#!/usr/bin/env rt\na;\n\n`x\ny`;\n");
}

#[test]
fn text_that_would_read_as_another_program_is_kept_apart() {
    ts("type A = B<<T>(x: T) => T>", "type A = B< <T>(x: T) => T>;\n");
    ts("type A = -1 | 1n", "type A = -1 | 1n;\n");
    ts("a - -b; + +c; - --d; 1 .x", "a - -b;\n+ +c;\n- --d;\n1 .x;\n");
    ts("f<T>\n/= a", "f<T>\n/= a;\n");
    ts("class A { @(b.c)\n d() {} }", "class A {\n  @(b.c)\n  d() {}\n}\n");
    ts("enum A { ['b'], [`c`] }", "enum A {\n  \"b\",\n  [`c`],\n}\n");
}

#[test]
fn templates_keep_their_text() {
    ts("a(`x ${ b+c }\n  y ${d}`)", "a(`x ${b + c}\n  y ${d}`);\n");
    ts("`${ (() => { // why\n  b() })() }`", "`${ (() => { // why\n  b() })() }`;\n");
}

#[test]
fn no_comma_follows_the_last_type_argument() {
    let long = "a".repeat(60);
    let (before, after) = (format!("type A = B<{long}, {long}>;"), format!("type A = B<\n  {long},\n  {long}\n>;\n"));
    ts(&before, &after);
    let (before, after) = (format!("type A<{long}, {long}> = 1;"), format!("type A<\n  {long},\n  {long},\n> = 1;\n"));
    ts(&before, &after);
}

#[test]
fn a_function_inside_the_call_of_an_arrow_is_one_level_deep() {
    ts("bench('a', (b) => b.iter(() => { f() }))", "bench(\"a\", (b) => b.iter(() => {\n  f();\n}));\n");
    ts("f(g(() => { a }))", "f(g(() => {\n  a;\n}));\n");
    ts("x = a && b.every(() => { c })", "x = a && b.every(() => {\n  c;\n});\n");
    ts("x = a ? b : f(() => { c })", "x = a ? b : f(() => {\n  c;\n});\n");
    ts("if (a) f(() => { c })", "if (a) f(() => {\n  c;\n});\n");
    let long = "a".repeat(88);
    ts(
        &format!("f((b) => {long}(() => {{ c }}), d)"),
        &format!("f(\n  (b) =>\n    {long}(() => {{\n      c;\n    }}),\n  d,\n);\n"),
    );
}

#[test]
fn an_object_type_on_the_line_of_the_others_is_one_level_deep() {
    ts("type A = B & {\n/** C. */\nc: D }", "type A = B & {\n  /** C. */\n  c: D;\n};\n");
    let long = "a".repeat(60);
    ts(
        &format!("type A = {{ b: 1 }} | {{ {long}: 1; {long}b: 2 }}"),
        &format!("type A = {{ b: 1 }} | {{\n  {long}: 1;\n  {long}b: 2;\n}};\n"),
    );
}

#[test]
fn a_long_template_does_not_break_what_comes_before_it() {
    let long = "s ".repeat(60);
    for before in ["const { a } = await b.sql", "await b.sql<World>", "const [a, b] = ", "f(a, b).sql<A, B>"] {
        let line = format!("{before}`{long}${{c}}`.one();\n");
        ts(&line, &line);
    }
    // What does not fit without the template breaks still.
    let (a, b) = ("a".repeat(50), "b".repeat(50));
    ts(&format!("const {{ {a}, {b} }} = c`{long}`"), &format!("const {{\n  {a},\n  {b},\n}} = c`{long}`;\n"));
}

#[test]
fn a_string_has_the_quotes_that_need_fewer_escapes() {
    ts(r#"f("{\"a\":1}", '{"a":1}')"#, "f('{\"a\":1}', '{\"a\":1}');\n");
    ts(r#"f('it\'s', "it's", 'a')"#, "f(\"it's\", \"it's\", \"a\");\n");
    // With as many of each, the double ones.
    ts(r#"f('"\'', "\"'")"#, "f(\"\\\"'\", \"\\\"'\");\n");
    ts(r#"f('\\"\n', "\\\"\u{41}")"#, "f('\\\\\"\\n', '\\\\\"\\u{41}');\n");
    ts(r#"type A = '"' | 'b'"#, "type A = '\"' | \"b\";\n");
}
