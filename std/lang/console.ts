// `console` (`contracts/language/api-globals.md`). Each call writes its lines at once, so those of two cores never mix.

import { duration, formatted } from "./console_format.ts";
import { Inspector } from "./inspect.ts";
import { consoleTime, consoleWrite } from "./native.ts";

/** The name of a counter or of a timer that a call gives none. */
const DEFAULT = "default";
const GROUP_INDENT = 2;

/** The state of the `console` of a core. */
class State {
  indent = "";
  readonly counts = new Map<string, number>();
  readonly timers = new Map<string, number>();
}

const state = new State();

export function log(...data: unknown[]): void {
  write(formatted(data), false);
}

export function info(...data: unknown[]): void {
  write(formatted(data), false);
}

export function debug(...data: unknown[]): void {
  write(formatted(data), false);
}

export function warn(...data: unknown[]): void {
  write(formatted(data), true);
}

export function error(...data: unknown[]): void {
  write(formatted(data), true);
}

export function trace(...data: unknown[]): void {
  const title = formatted(data);
  const { stack } = new Error(title);
  const lines = (stack ?? "").split("\n").filter((line) => line.startsWith("    at "));
  write([title === "" ? "Trace" : `Trace: ${title}`, ...lines].join("\n"), true);
}

export function assert(condition?: unknown, ...data: unknown[]): void {
  if (condition) {
    return;
  }
  const [first, ...rest] = data;
  if (typeof first === "string") {
    warn(`Assertion failed: ${first}`, ...rest);
  } else {
    warn("Assertion failed", ...data);
  }
}

export function count(label: string = DEFAULT): void {
  const times = (state.counts.get(label) ?? 0) + 1;
  state.counts.set(label, times);
  log(`${label}: ${times}`);
}

export function countReset(label: string = DEFAULT): void {
  if (!state.counts.delete(label)) {
    warn(`Count for '${label}' does not exist`);
  }
}

export function time(label: string = DEFAULT): void {
  if (state.timers.has(label)) {
    warn(`Label '${label}' already exists for console.time()`);
  } else {
    state.timers.set(label, consoleTime());
  }
}

export function timeEnd(label: string = DEFAULT): void {
  timed(label, "timeEnd", []);
  state.timers.delete(label);
}

export function timeLog(label: string = DEFAULT, ...data: unknown[]): void {
  timed(label, "timeLog", data);
}

export function group(...data: unknown[]): void {
  if (data.length > 0) {
    log(...data);
  }
  state.indent += " ".repeat(GROUP_INDENT);
}

export function groupEnd(): void {
  state.indent = state.indent.slice(GROUP_INDENT);
}

/** The options change how deep it goes: `null` or `Infinity` for all the levels. */
export function dir(value?: unknown, options?: { depth?: number | null }): void {
  const depth = options?.depth;
  const inspector = depth === undefined ? new Inspector() : new Inspector(depth ?? Infinity);
  write(inspector.text(value, 0), false);
}

function timed(label: string, name: string, data: unknown[]): void {
  const start = state.timers.get(label);
  if (start === undefined) {
    warn(`No such label '${label}' for console.${name}()`);
  } else {
    log(`${label}: ${duration(consoleTime() - start)}`, ...data);
  }
}

function write(text: string, toError: boolean): void {
  const lines = state.indent === ""
    ? text
    : `${state.indent}${text.replaceAll("\n", `\n${state.indent}`)}`;
  consoleWrite(`${lines}\n`, toError);
}

/** The rows of a list or of an object, with a column for each property of theirs. */
export function table(data?: unknown, columns?: readonly string[]): void {
  if (typeof data !== "object" || data === null) {
    log(data);
    return;
  }
  const isPairs = data instanceof Map;
  const isIterable = isPairs || data instanceof Set;
  const rows = rowsOf(data);
  const names: string[] = [];
  let hasValues = false;
  for (const [, value] of rows) {
    if (typeof value === "object" && value !== null && !isIterable) {
      for (const name of columns ?? Object.keys(value)) {
        if (!names.includes(name)) {
          names.push(name);
        }
      }
    } else {
      hasValues = true;
    }
  }
  const heads = [isIterable ? "(iteration index)" : "(index)"];
  if (isPairs) {
    heads.push("Key");
  }
  heads.push(...names);
  if (hasValues) {
    heads.push("Values");
  }
  const cells = rows.map(([index, value, key]) => {
    const row = [index];
    if (isPairs) {
      row.push(cellText(key));
    }
    const isRow = typeof value === "object" && value !== null && !isIterable;
    for (const name of names) {
      row.push(isRow ? cellOf(value, name) : "");
    }
    if (hasValues) {
      row.push(isRow ? "" : cellText(value));
    }
    return row;
  });
  write(drawn(heads, cells), false);
}

/** The index, the value and the key of each row. */
function rowsOf(data: object): [string, unknown, unknown][] {
  const rows: [string, unknown, unknown][] = [];
  if (data instanceof Map) {
    const values: unknown[] = [...data.values()];
    [...data.keys()].forEach((key: unknown, at) => rows.push([`${at}`, values[at], key]));
  } else if (data instanceof Set) {
    for (const value of data) {
      rows.push([`${rows.length}`, value, undefined]);
    }
  } else {
    const values: unknown[] = Object.values(data);
    Object.keys(data).forEach((name, at) => rows.push([name, values[at], undefined]));
  }
  return rows;
}

function cellOf(row: object, name: string): string {
  const at = Object.keys(row).indexOf(name);
  const values: unknown[] = Object.values(row);
  return at < 0 ? "" : cellText(values[at]);
}

/** A value of a cell: of an object, one level. */
function cellText(value: unknown): string {
  return new Inspector(0).text(value, 0);
}

function drawn(heads: readonly string[], rows: readonly string[][]): string {
  const widths = heads.map((head, at) =>
    rows.reduce((most, row) => Math.max(most, (row[at] ?? "").length), head.length) + 2);
  const line = (left: string, middle: string, right: string): string =>
    left + widths.map((width) => "─".repeat(width)).join(middle) + right;
  const row = (
    cells: readonly string[],
  ): string => `│${cells.map((cell, at) => ` ${cell}`.padEnd(widths[at] ?? 0)).join("│")}│`;
  return [
    line("┌", "┬", "┐"),
    row(heads),
    line("├", "┼", "┤"),
    ...rows.map(row),
    line("└", "┴", "┘"),
  ].join("\n");
}
