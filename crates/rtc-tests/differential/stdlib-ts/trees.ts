// The trees of `rt:json`: pointers, patches and equality.
import { json } from "rt:json";

const TEXT = '{"b":[1,{"c":null}],"a":{"x/y":true,"~":"tilde"},"n":-1.50e1}';

export function run(): string {
  const tree = json.value(TEXT);
  const lines = [JSON.stringify(tree)];
  for (const path of ["", "/b/1/c", "/a/x~1y", "/a/~0", "/n", "/b/2", "/b/01", "a"]) {
    lines.push(`${path}: ${JSON.stringify(json.pointer(tree, path) ?? "nothing")}`);
  }
  const patched = json.merge(tree, json.value('{"b":null,"a":{"~":null,"new":[{}]},"n":{"m":null}}'));
  lines.push(JSON.stringify(patched), JSON.stringify(tree));
  lines.push(String(json.equals(tree, json.value(TEXT))), String(json.equals(tree, patched)));
  lines.push(json.stringify({ b: [1, {}], a: "é" }, { sortKeys: true, indent: 1 }));
  return lines.join("\n");
}

console.log(run());
