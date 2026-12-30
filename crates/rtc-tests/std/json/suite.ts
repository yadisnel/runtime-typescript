// @data: suite crates/rt-std-json/tests/data/jsontestsuite.tsv
// JSONTestSuite (026 SC-001) read as a tree and as an `unknown`: the cases that start with `y` are JSON, those with `n`
// are not, and each parser decides those with `i` and `t`.
import { Bytes } from "rt:bytes";
import { json } from "rt:json";
import { u8 } from "rt:num";

import { text as suite } from "./suite.ts";

/** The bytes of a field: `x*n+y` is `x` repeated `n` times and then `y`, both in hexadecimal. */
function bytesOf(field: string): Bytes {
  const [unit = "", rest] = field.split("*");
  if (rest === undefined) {
    return Bytes.from(inHex(unit));
  }
  const [times, tail = ""] = rest.split("+");
  return Bytes.from([...Array.from({ length: Number(times) }, () => inHex(unit)).flat(), ...inHex(tail)]);
}

function inHex(digits: string): u8[] {
  return (digits.match(/../g) ?? []).map((pair) => u8(parseInt(pair, 16)));
}

function problem(read: () => void): string {
  try {
    read();
    return "";
  } catch (error) {
    return error instanceof SyntaxError ? `${error.code}` : "another";
  }
}

export function run(): string {
  const counts = new Map<string, number>();
  const lines: string[] = [];
  for (const line of suite.split("\n")) {
    const [name = "", field = ""] = line.split("\t");
    if (name === "" || name.startsWith("#")) {
      continue;
    }
    const bytes = bytesOf(field);
    const found = problem(() => json.value(bytes));
    if (problem(() => json.parse<unknown>(bytes)) !== found) {
      lines.push(`${name}: the decoder says another thing`);
    }
    const group = name.slice(0, 1);
    const key = `${group} ${found === "" ? "read" : "refused"}`;
    counts.set(key, (counts.get(key) ?? 0) + 1);
    if (group === "i" && found !== "") {
      lines.push(`${name}: ${found}`);
    }
  }
  return [...lines, ...[...counts].map(([key, count]) => `${key}: ${count}`).sort()].join("\n");
}
