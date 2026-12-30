// Trees of JSON (026): order, pointers, equality and merge patches with the examples of RFC 6901 and RFC 7396.
import { json, JsonObject, type JsonValue } from "rt:json";

const lines: string[] = [];

function print(...values: unknown[]): void {
  lines.push(values.map((value) => String(value)).join(" "));
}

const tree = json.value('{"b": 1, "2": [true, null, {"x": "y"}], "1": 1e999, "b": 2}');
if (tree instanceof JsonObject) {
  print(tree.keys().join(), `${tree.size}`, tree.get("b"), tree.has("c"), tree.get("1"));
  print(tree.entries().map(([key]) => key).join());
}
print(JSON.stringify(tree), json.stringify(tree));

const example = json.value(
  '{"foo": ["bar", "baz"], "": 0, "a/b": 1, "c%d": 2, "e^f": 3, "g|h": 4, "i\\\\j": 5, "k\\"l": 6, " ": 7, "m~n": 8}',
);
for (
  const path of ["", "/foo", "/foo/0", "/", "/a~1b", "/c%d", "/e^f", "/g|h", "/i\\j", '/k"l', "/ ", "/m~0n"]
) {
  const found = json.pointer(example, path);
  print(`"${path}"`, found === undefined ? "none" : JSON.stringify(found));
}
for (const path of ["foo", "/foo/2", "/foo/01", "/foo/-", "/none/x"]) {
  print(`"${path}"`, json.pointer(example, path) === undefined);
}

function same(a: string, b: string): boolean {
  return json.equals(json.value(a), json.value(b));
}
print(same('{"a": 1, "b": [1.0, 2]}', '{"b": [1, 2], "a": 1}'), same("[1, 2]", "[2, 1]"));
print(same('{"a": null}', "{}"), same("0", "-0"), same('"1"', "1"), same("[]", "{}"));

const patches: [string, string][] = [
  ['{"a":"b"}', '{"a":"c"}'],
  ['{"a":"b"}', '{"b":"c"}'],
  ['{"a":"b"}', '{"a":null}'],
  ['{"a":"b","b":"c"}', '{"a":null}'],
  ['{"a":["b"]}', '{"a":"c"}'],
  ['{"a":"c"}', '{"a":["b"]}'],
  ['{"a":{"b":"c"}}', '{"a":{"b":"d","c":null}}'],
  ['{"a":[{"b":"c"}]}', '{"a":[1]}'],
  ['["a","b"]', '["c","d"]'],
  ['{"a":"b"}', '["c"]'],
  ['{"a":"foo"}', "null"],
  ['{"a":"foo"}', '"bar"'],
  ['{"e":null}', '{"a":1}'],
  ["[1,2]", '{"a":"b","c":null}'],
  ["{}", '{"a":{"bb":{"ccc":null}}}'],
];
for (const [target, patch] of patches) {
  print(JSON.stringify(json.merge(json.value(target), json.value(patch))));
}
const values: JsonValue[] = [null, true, "a", 1];
print(JSON.stringify(values));

export function run(): string {
  return lines.join("\n");
}
