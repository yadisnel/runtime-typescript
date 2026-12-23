import type { Formattable } from "./builder.ts";
import { keysOf, shownOf } from "./native.ts";

const ESCAPED = "\"\\\n\r\t";
const ESCAPES: readonly string[] = ["\\\"", "\\\\", "\\n", "\\r", "\\t"];

function quoted(text: string): string {
  let out = "\"";
  for (const c of text) {
    out += ESCAPES[ESCAPED.indexOf(c)] ?? c;
  }
  return `${out}"`;
}

function propertiesOf(value: object, around: readonly object[]): string {
  if (around.includes(value)) {
    return "[Circular]";
  }
  const inside = [...around, value];
  const values = shownOf<object, Formattable>(value).map((held) => shown(held, inside));
  if (Array.isArray(value)) {
    return `[${values.join(", ")}]`;
  }
  const names = keysOf(value);
  return names.length === 0
    ? "{}"
    : `{ ${names.map((name, i) => `${name}: ${values[i] ?? ""}`).join(", ")} }`;
}

function shown(value: Formattable, around: readonly object[]): string {
  if (typeof value === "string") {
    return quoted(value);
  }
  if (typeof value === "bigint") {
    return `${value}n`;
  }
  return typeof value === "object" && value !== null ? propertiesOf(value, around) : `${value}`;
}

/** A value as in the code of a program: texts between quotes, and objects and arrays with what they have. */
export function debugText(value: Formattable): string {
  return shown(value, []);
}
