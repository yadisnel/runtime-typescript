//! Where a comparison has too many parts, the official compiler gives up with an error (007 T023, FR-004): TS2590 for
//! the literal of an array with a great many shapes and TS2859 for two unions. The programs are made here because of
//! their length; the limits are those of the official compiler 7.0.2 on the same programs.

use rtc_types::{Checked, File, check};

fn numbers(text: &str) -> Vec<u32> {
    let Checked { diagnostics, .. } = check(&[File { name: "main.ts", text }]);
    diagnostics.iter().filter(|d| !d.code.starts_with("strict::")).map(|d| official(d.code, d.official)).collect()
}

fn official(code: &str, number: u32) -> u32 {
    let row = rtc_types::codes::CODES.iter().find(|row| row.name == code);
    if number == 0 { row.map_or(0, |row| row.official[0]) } else { number }
}

/// An array of `count` objects, each with another literal type.
fn shapes(count: usize) -> String {
    let elements: Vec<String> = (0..count).map(|value| format!("{{ value: {value} as {value} }}")).collect();
    format!("export const list = [{}];", elements.join(", "))
}

#[test]
fn an_array_literal_takes_1001_shapes_and_no_more() {
    assert_eq!(numbers(&shapes(1001)), []);
    assert_eq!(numbers(&shapes(1002)), [2590]);
}

#[test]
fn primitives_are_not_compared_one_by_one() {
    let elements: Vec<String> = (0..3000).map(|value| format!("{value} as {value}")).collect();
    assert_eq!(numbers(&format!("export const list = [{}];", elements.join(", "))), []);
}

/// Two functions that give a variable an intersection with a large union: of the union itself, and of one with `null`.
fn unions(digits: usize) -> String {
    let digits: Vec<String> = (0..digits).map(|digit| format!("'{digit}'")).collect();
    let digits = digits.join(" | ");
    format!(
        "type Digit = {digits};
type Codes = `${{Digit}}${{Digit}}${{Digit}}${{Digit}}` | undefined;
type Shapes = {{ a: string }} | {{ b: number }};
export function same(into: Codes, from: Codes & Shapes): void {{
  into = from;
}}
export function wider(into: Codes | null, from: Codes & Shapes): void {{
  into = from;
}}
"
    )
}

#[test]
fn an_intersection_is_not_compared_with_each_member_of_another_large_union() {
    assert_eq!(numbers(&unions(7)), [2859]);
    assert_eq!(numbers(&unions(6)), []);
}
