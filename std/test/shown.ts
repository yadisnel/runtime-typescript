// A value as the lines of a message, and what two of them differ in.

import { TypedArray } from "../lang/typed_array.ts";
import { bytesOf, entriesOf, fieldsOf, kindOf, labelOf } from "./equal.ts";

const INDENT = "  ";
const PLAIN = /^[A-Za-z_$][\w$]*$/;
/** The most cells of the table that finds the lines in common; longer texts are shown whole. */
const MAX_CELLS = 1_000_000;
/** The lines without changes that are shown around one with them. */
const CONTEXT = 3;

function shownList(start: string, items: readonly string[], end: string): string {
  if (items.length === 0) {
    return start + end;
  }
  const lines = items.map((item) => `${INDENT}${item.replaceAll("\n", `\n${INDENT}`)},\n`);
  return `${start}\n${lines.join("")}${end}`;
}

function shownObject(value: object, around: readonly object[]): string {
  if (around.includes(value)) {
    return "[Circular]";
  }
  const inside = [...around, value];
  if (Array.isArray(value)) {
    return shownList("[", value.map((item: unknown) => shown(item, inside)), "]");
  }
  if (value instanceof Date) {
    return Number.isNaN(value.getTime()) ? "Invalid Date" : `Date ${value.toISOString()}`;
  }
  const bytes = bytesOf(value);
  if (bytes !== null) {
    const items = value instanceof TypedArray ? value.join(", ") : bytes.join(", ");
    return `${kindOf(value)}${labelOf(value)} [${items}]`;
  }
  if (value instanceof Error) {
    const code = value.code === undefined ? "" : ` [${value.code}]`;
    return `[${value.name}${code}: ${value.message}]`;
  }
  const held = entriesOf(value);
  if (held !== null) {
    const isSet = held.kind.endsWith("Set");
    const items = held.entries.map(([key, item]) =>
      isSet ? shown(key, inside) : `${shown(key, inside)} => ${shown(item, inside)}`);
    return shownList(`${held.kind} {`, items, "}");
  }
  const fields = [...fieldsOf(value)];
  const text = String(value);
  if (fields.length === 0 && text !== "[object Object]") {
    return text;
  }
  const name = (key: string): string => (PLAIN.test(key) ? key : JSON.stringify(key));
  return shownList("{", fields.map(([key, item]) => `${name(key)}: ${shown(item, inside)}`), "}");
}

/** A value as in the code of a program, with a line for each thing that it holds. */
export function shown(value: unknown, around: readonly object[] = []): string {
  if (typeof value === "string") {
    return JSON.stringify(value);
  }
  if (typeof value === "bigint") {
    return `${value}n`;
  }
  if (Object.is(value, -0)) {
    return "-0";
  }
  if (typeof value === "function") {
    return "[Function]";
  }
  return typeof value === "object" && value !== null ? shownObject(value, around) : String(value);
}

/** The lines of both texts: `-` before one of the expected alone, `+` before one of the received alone. */
function changes(expected: readonly string[], received: readonly string[]): string[] {
  const width = received.length + 1;
  // How many lines the rest of the two texts have in common, from each pair of lines on.
  const common = new Array<number>((expected.length + 1) * width).fill(0);
  const at = (row: number, column: number): number => common[row * width + column] ?? 0;
  for (let row = expected.length - 1; row >= 0; row -= 1) {
    for (let column = received.length - 1; column >= 0; column -= 1) {
      common[row * width + column] = expected[row] === received[column]
        ? at(row + 1, column + 1) + 1
        : Math.max(at(row + 1, column), at(row, column + 1));
    }
  }
  const out: string[] = [];
  let [left, right] = [0, 0];
  while (left < expected.length || right < received.length) {
    if (left < expected.length && right < received.length && expected[left] === received[right]) {
      out.push(`  ${expected[left] ?? ""}`);
      left += 1;
      right += 1;
    } else if (
      right >= received.length ||
      (left < expected.length && at(left + 1, right) >= at(left, right + 1))
    ) {
      out.push(`- ${expected[left] ?? ""}`);
      left += 1;
    } else {
      out.push(`+ ${received[right] ?? ""}`);
      right += 1;
    }
  }
  return out;
}

/** What two texts differ in, line by line, with some lines around. */
export function diff(expected: string, received: string): string {
  const [left, right] = [expected.split("\n"), received.split("\n")];
  if (left.length * right.length > MAX_CELLS || (left.length === 1 && right.length === 1)) {
    return `expected: ${expected}\nreceived: ${received}`;
  }
  const lines = changes(left, right);
  const isNear = (at: number): boolean =>
    lines.slice(Math.max(at - CONTEXT, 0), at + CONTEXT + 1).some((line) => !line.startsWith("  "));
  const out: string[] = ["- expected", "+ received", ""];
  lines.forEach((line, at) => {
    if (isNear(at)) {
      out.push(line);
    } else if (at === 0 || isNear(at - 1)) {
      out.push("  ...");
    }
  });
  return out.join("\n");
}
