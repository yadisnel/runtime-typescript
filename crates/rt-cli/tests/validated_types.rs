//! The types that `rt check` finds without a validator (048 FR-002).

#[path = "support/library.rs"]
mod library;

use library::checked;

const SOURCE: &str = r#"import { is as fits, jsonSchema, type Pattern, validate, validator } from "rt:validate";
import * as v from "rt:validate";
class Point {
  x = 1;
}
interface Held { at: Point; list: { run: () => void }[] }
type Plate = { id: string & Pattern<"[a"> };
function read<T>(value: unknown): T {
  return validate<T>(value);
}
function wrong(value: unknown): void {
  validate<Held>(value);
  v.tryValidate<bigint | string>(value);
  fits<Record<string, number>>(value);
  validator<[string, number?]>();
  jsonSchema<{ run: () => void }>();
  const point: Point = validate(value);
  console.log(point.x, validate<Plate>(value).id, validate<string>(value));
}
export { read, wrong };
"#;

#[test]
fn a_type_without_a_validator_is_reported_at_its_call() {
    let (codes, shown) = checked(&[("src/main.ts".to_owned(), SOURCE.to_owned())]);
    // `Record<string, number>` is no type of the language either.
    let mut expected = vec!["validate::type"; 6];
    expected.insert(0, "strict::index-signature");
    expected.push("validate::pattern");
    assert_eq!(codes, expected, "{shown}");
    let messages = [
        ("no value can be validated as a `Point`", "12:11"),
        ("no value can be validated as a `bigint`", "13:16"),
        ("no value can be validated as a `{ [key: string]: number; }`", "14:7"),
        ("no value can be validated as a `[string, number?]`", "15:12"),
        ("no value can be validated as a `() => void`", "16:13"),
        ("no value can be validated as a `Point`", "17:24"),
        ("`[a` is not a regular expression", "18:32"),
    ];
    for (message, place) in messages {
        assert!(shown.contains(&format!("{message}\n")), "no `{message}` in\n{shown}");
        assert!(shown.contains(&format!("src/main.ts:{place}\n")), "nothing at {place} in\n{shown}");
    }
}

const PACKED: &str = r#"import { Bytes } from "rt:bytes";
import { msgpack } from "rt:encoding";
class Point {
  x = 1;
}
interface Held { data: Bytes; at: Date; next: Held | null; count: u64 }
interface Wrong { at: Point }
export function read(data: Uint8Array): number {
  return msgpack.decode<Held>(data).data.length === 0 ? 0 : msgpack.decode<Wrong>(data).at.x;
}
"#;

#[test]
fn messagepack_gives_bytes_and_dates_and_no_object_of_another_class() {
    let (codes, shown) = checked(&[("src/main.ts".to_owned(), PACKED.to_owned())]);
    assert_eq!(codes, ["validate::type"], "{shown}");
    assert!(shown.contains("no value can be validated as a `Point`\n"), "{shown}");
}
