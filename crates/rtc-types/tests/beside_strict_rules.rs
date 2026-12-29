//! The errors of the official compiler in programs that use what the strict language leaves out (003): the checker still
//! types those parts, and reports what is wrong in them (007 T023).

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
