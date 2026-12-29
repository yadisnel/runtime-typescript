//! The type of what `comptime` gives (015 T004, JD-082): read-only in every part, or its own type when a part of it is an
//! object that its methods may write.

use std::collections::HashMap;

use rtc_syntax::parse::{FileKind, parse_file};
use rtc_types::{File, Linked, check_linked};

const ENVIRONMENT: &str = include_str!("../../rt-project/templates/new/rt-env.d.ts");

/// The code of each error in `text`, with its line.
fn errors(text: &str) -> Vec<(usize, String)> {
    let module = parse_file(text.as_bytes(), FileKind::Ts).program;
    let file = File { name: "main.ts", text };
    let checked = check_linked(vec![Linked { file, module, imports: HashMap::new() }], ENVIRONMENT);
    let line = |start: u32| text[..start as usize].matches('\n').count() + 1;
    checked.diagnostics.iter().map(|d| (line(d.start), format!("{} {}", d.code, d.message))).collect()
}

/// The lines with an error.
fn lines(text: &str) -> Vec<usize> {
    errors(text).into_iter().map(|(line, _)| line).collect()
}

#[test]
fn no_part_of_a_result_can_be_written() {
    let text = "const list = comptime(() => [[1], [2]]);
list.push([3]);
list[0]?.push(3);
const pair = comptime((): [number, string] => [1, \"a\"]);
pair[0] = 2;
const object = comptime(() => ({ a: { b: 1 } }));
object.a = { b: 2 };
object.a.b = 2;
const map = comptime(() => new Map([[\"a\", new Set([1])]]));
map.set(\"b\", new Set());
map.get(\"a\")?.add(2);
const either = comptime((): number[] | undefined => [1]);
either?.push(2);
const wide: number[] = comptime(() => [1]);
";
    assert_eq!(lines(text), [2, 3, 5, 7, 8, 10, 11, 13, 14], "{:?}", errors(text));
    assert!(errors(text)[0].1.ends_with("on type 'readonly (readonly number[])[]'."), "{:?}", errors(text)[0]);
}

#[test]
fn a_result_is_read_as_before() {
    let text = "interface Tree { value: string; children: Tree[] }
interface Fixed { readonly value: string; readonly children: readonly Fixed[] }
const tree = comptime((): Tree => ({ value: \"a\", children: [] }));
const first: string | undefined = tree.children[0]?.children[0]?.value;
const fixed: Fixed = tree;
tree.children[0]?.children.push(tree);
const known = comptime((): Fixed => ({ value: \"a\", children: [] }));
const same: Fixed = known;
const count: number = comptime(() => 1);
const names: ReadonlyMap<string, readonly number[]> = comptime(() => new Map([[\"a\", [1]]]));
const sizes: readonly number[] = comptime(() => [1]).map((n) => n + 1);
export const all = [first, fixed, same, count, names, sizes];
";
    assert_eq!(lines(text), [6], "{:?}", errors(text));
}

#[test]
fn a_result_that_its_methods_may_write_keeps_its_type() {
    let text = "class Counter { count = 0; list: number[] = []; next(): number { return this.count++; } }
const counter: Counter = comptime(() => new Counter());
counter.list.push(counter.next());
const all = comptime(() => ({ days: [new Date(0)], names: [\"a\"] }));
all.names.push(\"b\");
const bytes: Uint8Array = comptime(() => new Uint8Array(2));
bytes[0] = 1;
";
    assert_eq!(errors(text), []);
}

#[test]
fn a_function_of_the_program_named_comptime_is_another_one() {
    let text = "function comptime<T>(f: () => T): T { return f(); }
const list = comptime(() => [1]);
list.push(2);
";
    assert_eq!(errors(text), []);
}
