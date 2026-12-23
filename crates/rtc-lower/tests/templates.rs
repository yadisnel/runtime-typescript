//! The calls of `format` whose template is known (025 FR-002): their code has the parts of the template, and calls only
//! the functions that write a value.

use rtc_analysis::analyze;
use rtc_analysis::parallel::Here;
use rtc_ir::Op;
use rtc_lower::{Options, lower};
use rtc_types::{File, check};

/// The functions of `std/text/format.ts` that the lowering knows, without their work.
const LIBRARY: &str = r#"
export function format(template: string, ...args: (number | string | object)[]): string {
  const out: string[] = [];
  formatTo(out, template, ...args);
  return out.join("");
}
export function formatTo(out: string[], template: string, ...args: (number | string | object)[]): void {
  appendTo(out, fitted(fieldOf(args[0]!, template), "", "", false, false, false, 0, 0, ""));
}
function appendTo(out: string[], text: string): void {
  out.push(text);
}
function fieldOf(last: number | string | object, name: string): number | string | object {
  return name === "" ? last : name;
}
function fitted(
  value: number | string | object, fill: string, align: string, plus: boolean, prefix: boolean, zeros: boolean,
  width: number, precision: number, kind: string,
): string {
  return typeof value === "string" ? value + fill + align + kind : `${width + precision}${plus}${prefix}${zeros}`;
}
"#;

/// The functions of the library that `f`, with these statements, calls.
fn called(body: &str) -> Vec<String> {
    let main = format!(
        "import {{ format, formatTo }} from \"./rt:text/format.ts\";\nconst KNOWN = \"{{:>4}}\";\n\
         export function f(n: number, s: string, all: number[], out: string[]): unknown {{\n{body}\n}}\n"
    );
    let files = [File { name: "main.ts", text: &main }, File { name: "rt:text/format.ts", text: LIBRARY }];
    let checked = check(&files).link();
    assert!(checked.diagnostics.is_empty(), "{:?}", checked.diagnostics);
    let handlers = vec![(0, "f".to_owned())];
    let analysis = analyze(&checked.program, &rtc_analysis::Options { handlers, ..Default::default() }, &Here);
    let lowered = lower(analysis, &files, Options::default());
    assert!(lowered.unsupported.is_empty(), "{:?}", lowered.unsupported);
    let functions = lowered.program.modules.iter().flat_map(|module| &module.functions);
    let function = functions.into_iter().find(|function| function.name == "main.ts#f").expect("the function");
    let ops = function.blocks.iter().flat_map(|block| &block.insts).map(|inst| &inst.op);
    let names = ops.filter_map(|op| if let Op::Call { function, .. } = op { Some(function) } else { None });
    names.filter_map(|name| name.strip_prefix("rt:text/format.ts#")).map(str::to_owned).collect()
}

#[test]
fn a_known_template_is_not_read_by_the_program() {
    assert!(called("return format(\"{} and {{{1}}}\", n, s);").is_empty());
    assert!(called("return format(\"text\");").is_empty());
    assert_eq!(called("return format(\"{:.2} {}\", n, { a: 1 });"), ["fitted", "fitted"]);
    assert_eq!(called("return format(KNOWN, s);"), ["fitted"]);
    assert_eq!(called("return format(\"{a}\", { a: 1 });"), ["fieldOf", "fitted"]);
    assert_eq!(called("formatTo(out, \"n: {}\", n); return out;"), ["appendTo", "appendTo"]);
}

#[test]
fn the_function_reads_any_other_template() {
    for body in [
        "return format(s, n);",
        "return format(\"{} {}\", ...all);",
        "return format(\"{} {}\", n);",
        "return format(\"{a}\");",
        "return format(\"{\", n);",
    ] {
        assert_eq!(called(body), ["format"], "{body}");
    }
    assert_eq!(called("formatTo(out, s, n); return out;"), ["formatTo"]);
}
