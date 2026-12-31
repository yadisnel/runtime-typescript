//! The errors of the official compiler in programs that use what the strict language leaves out: the checker still
//! types those parts, and reports what is wrong in them.

use rtc_types::{File, check};

/// The line of each error of `text` that is none of the strict language's own.
fn lines(text: &str) -> Vec<usize> {
    let checked = check(&[File { name: "main.ts", text }]);
    let own = checked.diagnostics.iter().filter(|d| !d.code.starts_with("strict::"));
    let mut lines: Vec<usize> = own.map(|d| text[..d.start as usize].matches('\n').count() + 1).collect();
    lines.sort_unstable();
    lines
}

#[test]
fn a_literal_that_spreads_a_type_parameter_is_of_that_type_and_of_what_is_around() {
    assert_eq!(lines(SPREADS), [12, 16, 19, 22, 25, 28]);
}

#[test]
fn a_namespace_that_nothing_declares_is_reported_in_every_part_of_a_type() {
    assert_eq!(lines(NAMESPACES), [1, 1, 1, 2, 3]);
}

#[test]
fn a_list_method_that_returns_this_gives_the_interface_that_extends_the_list() {
    assert_eq!(lines(NAMED_LIST), [5]);
}

#[test]
fn what_the_strict_language_leaves_out_has_its_type() {
    assert_eq!(lines(LEFT_OUT), [2, 4, 5, 7, 8, 12, 18, 19, 23]);
}

/// The official compiler gives TS2322 for all of them.
const LEFT_OUT: &str = r#"const lit = { m() { return () => this.m(); }, n: 1 };
const f: string = lit.m()()();
const d2 = { m() { return 1; }, n() { return this.m(); } };
const e2: string = d2.m();
const e3: string = d2.n();
const d4 = { n() { return this.m(); }, m() { return 1; }, get g() { return this.n(); } };
const e4: string = d4.n();
const e5: string = d4.g;
class Point {
  x = 1;
}
const wrong: number = Point.prototype;
const right: Point = Point.prototype;
function named(value: { name: string } | string): string {
  return typeof value === "function" ? value.name : "none";
}
const shape = { side: 2, area(): number { return this.side * this.side; } };
const area: string = shape.area();
const wide = { side: 2, name(): string { return this.side; } };
function read<T>(source = class { static held: T }): T {
  return source.held;
}
const letter: number = read(class { static held = "hello" });
export { area, e2, e3, e4, e5, f, letter, named, right, wide, wrong };
"#;

/// The official compiler gives TS2339 for the member of what `concat` gives.
const NAMED_LIST: &str = r"interface Names extends Array<string> {
  owner: string;
}
function owned(names: Names): string {
  names.concat([]).owner;
  names.fill('a').owner.length;
  return names.sort().owner;
}
void owned;
";

/// The official compiler gives TS2322 for the literals, TS2339 for the member and TS2698 for what is no object.
const SPREADS: &str = r"interface Named {
  name: string;
}
function copied<T extends Named>(item: T): T {
  const copy = { ...item };
  return copy;
}
function widened<T extends Named>(item: T): T {
  return { ...item, size: 1 };
}
function around<T extends Named, U>(item: T, other: U): null {
  return { before: 1, ...item, between: 2, ...other, after: 3 };
}
function replaced<T extends Named>(item: T): string {
  const both = { ...item, name: 1 };
  return both.name.missing;
}
function partial<T extends Named>(item: Partial<T>): null {
  return { ...item, size: 1 };
}
function maybe<T extends Named>(item?: T): null {
  return { size: 1, ...item };
}
function text<T extends string>(item: T): object {
  return { ...item };
}
function nothing<T extends undefined>(item: T): object {
  return { ...item };
}

void [copied, widened, around, replaced, partial, maybe, text, nothing];
";

/// The official compiler gives TS2503.
const NAMESPACES: &str = r"type Compared<T> = T extends Missing.One ? Missing.Two<T> : Missing.Three;
type Mapped<T> = { [K in keyof T]: Missing.Four };
type Bounded<T extends Missing.Five> = T;

namespace Known {
  export interface One {
    one: 1;
  }
}
enum Kinds {
  First,
}
type Fine<T> = T extends Known.One ? Kinds.First : T;
namespace Outer {
  export namespace Inner {
    export type Text = string;
  }
  export type Again<T> = T extends Inner.Text ? 1 : 2;
}

export type { Bounded, Compared, Fine, Mapped, Outer };
";
