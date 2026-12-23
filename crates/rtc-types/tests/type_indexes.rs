//! Indexed access types over index signatures and symbols (007 FR-001), which the strict rules do not take: what the
//! type checker says of them is compared here with the errors of the official compiler (7.0.2), by line and column.

use rtc_syntax::source_map::LineIndex;
use rtc_types::{File, check};

const PROGRAM: &str = r#"type ByText = { [name: string]: number };
type ByNumber = { [place: number]: number };
type OfText = [ByText["any"], ByText[string], ByText[number]];
type OfNumber = [ByNumber[number], ByNumber["1"], ByNumber[2], ByNumber["one"], ByNumber[string]];
const sign = Symbol("sign");
type Row = { id: 1 };
type OfSymbol = [{ [sign]: 1 }[typeof sign], Row[typeof sign]];
const one: { [sign]: 1 }[typeof sign] = 2;
const place: ByNumber[2] = "x";
void [one, place];
"#;

/// Where the official compiler reports an error in the program.
const OFFICIAL: [&str; 5] = ["4:73", "4:90", "7:50", "8:7", "9:7"];

#[test]
fn an_indexed_access_type_reads_index_signatures_and_symbols() {
    let index = LineIndex::new(PROGRAM);
    let checked = check(&[File { name: "main.ts", text: PROGRAM }]);
    let errors = checked.diagnostics.iter().filter(|found| !found.code.starts_with("strict::"));
    let mut found: Vec<(u32, u32)> =
        errors.map(|found| index.position(found.start)).map(|at| (at.line, at.column)).collect();
    found.sort_unstable();
    let found: Vec<String> = found.into_iter().map(|(line, column)| format!("{line}:{column}")).collect();
    assert_eq!(found, OFFICIAL);
}
