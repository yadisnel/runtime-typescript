//! The modules of the library are checked before those of the program, so what the program writes changes none of the
//! numbers of their symbols. The types that are opened once every module is checked come after those of the program.

use rtc_types::{File, check};

/// A module whose signatures and bodies make more types and symbols than the other one.
const LARGE: &str = "interface Point { x: number; y: string }\nclass Held<T> { constructor(readonly value: T) {} }\n\
    export function first(points: Point[]): string | undefined {\n  const held = new Held(points);\n  \
    return held.value.map((point) => `${point.y}${point.x}`).at(0);\n}\n";
const SMALL: &str =
    "export function first(list: string[]): string | undefined {\n  return list.map((one) => one).at(0);\n}\n";

/// The symbols of the library in the program of `text`: the number of each one and its name.
fn of_the_library(text: &str) -> Vec<(usize, String)> {
    let checked = check(&[File { name: "main.ts", text }]);
    assert_eq!(checked.diagnostics, []);
    let symbols = checked.program.symbols.iter().enumerate();
    symbols.filter(|(_, symbol)| symbol.file > 0).map(|(at, symbol)| (at, symbol.name.clone())).collect()
}

#[test]
fn the_numbers_of_the_library_do_not_depend_on_the_program() {
    let small = of_the_library(SMALL);
    assert!(small.len() > 1000, "{}", small.len());
    let large = of_the_library(LARGE);
    assert_eq!(small.len(), large.len());
    let other = small.iter().zip(&large).find(|(one, other)| one != other);
    assert_eq!(other, None);
}
