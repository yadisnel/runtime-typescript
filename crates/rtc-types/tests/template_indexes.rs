//! Index signatures by a template literal type (007 FR-001). The strict rules do not take them, so what the type checker
//! says of them is compared here with the errors of the official compiler (7.0.2), by line and column.

use rtc_syntax::source_map::LineIndex;
use rtc_types::{File, check};

const PROGRAM: &str = r#"type Styles = {
  [name: `data-${string}`]: string;
  [name: `size-${number}`]: number;
  id: boolean;
};
const styles: Styles = { id: true, "data-a": "x", "size-1": 2 };
const wrongData: Styles = { id: true, "data-a": 3 };
const noName: Styles = { id: true, other: 3 };
const data: string | undefined = styles["data-b"];
const size: string | undefined = styles["size-4"];
const unknownName = styles["size-x"];
function byName(name: string): void {
  console.log(styles[`data-${name}`], styles[name]);
}
type StyleKeys = { [K in keyof Styles]: K };
declare const styleKeys: StyleKeys;
const keyOfData: `data-${string}` | undefined = styleKeys["data-z"];
const open: { [name: string]: string | number | boolean } = styles;
const both: { [name: `a${string}` | `b${string}`]: number } = { a1: 1, b1: "2" };
const onlyData: { [name: `data-${string}`]: string } = { "data-a": "x" };
const fromOpen: { [name: `data-${string}`]: number } = { ...onlyData };
const lengths: Record<`${number}px`, number> = { "1px": 1, "2em": 2 };
const four = 4;
const wide: number | undefined = lengths[`${four}px`];
type Sizes = Record<`size-${number}`, boolean>;
const isLarge: Sizes["size-4"] = 1;
type Fixed = { readonly [name: `data-${string}`]: string; [name: string]: string };
declare const fixed: Fixed;
fixed["data-a"] = "y";
fixed["other"] = "y";
console.log(wrongData, noName, data, size, unknownName, byName, keyOfData, open, both, fromOpen, wide, isLarge);
"#;

/// Where the official compiler reports an error in the program.
const OFFICIAL: [&str; 10] = ["7:39", "8:36", "10:7", "11:21", "13:39", "19:72", "21:7", "22:60", "26:7", "29:1"];

#[test]
fn an_index_signature_by_a_template_takes_the_names_among_its_texts() {
    let index = LineIndex::new(PROGRAM);
    let checked = check(&[File { name: "main.ts", text: PROGRAM }]);
    let errors = checked.diagnostics.iter().filter(|found| found.code != "strict::index-signature");
    let mut found: Vec<(u32, u32)> =
        errors.map(|found| index.position(found.start)).map(|at| (at.line, at.column)).collect();
    found.sort_unstable();
    let found: Vec<String> = found.into_iter().map(|(line, column)| format!("{line}:{column}")).collect();
    assert_eq!(found, OFFICIAL);
}
