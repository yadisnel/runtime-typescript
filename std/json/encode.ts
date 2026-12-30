// The text of a value, with the options of `json.stringify`.

import { jsonIndent } from "../lang/native.ts";
import {
  jsonReadEnter,
  jsonReadKey,
  jsonReadMore,
  jsonReadNext,
  jsonReadOpen,
  jsonReadRaw,
} from "./native.ts";
import { HAS_MORE, LIST, OBJECT } from "./value.ts";

export interface StringifyOptions {
  /** What goes before an entry for each level it is in: a text, or how many spaces, up to ten characters. */
  readonly indent?: i32 | string;
  /** Whether the keys of each object go in the order of their UTF-16 units. */
  readonly sortKeys?: boolean;
}

/** An entry of an object: its key and the text of its value. */
export interface Entry {
  readonly key: string;
  readonly value: string;
}

/** How many characters `indent` gives at most to each level. */
const MAX_INDENT = 10;

export function written<T>(value: T, options: StringifyOptions): string {
  const text = JSON.stringify(value);
  const ordered = options.sortKeys === true ? sorted(text) : text;
  const indent = indentOf(options.indent);
  return indent === "" ? ordered : jsonIndent(ordered, indent);
}

function indentOf(indent: i32 | string | undefined): string {
  if (typeof indent === "string") {
    return indent.slice(0, MAX_INDENT);
  }
  return indent === undefined || indent < 0 ? "" : " ".repeat(Math.min(indent, MAX_INDENT));
}

/** The text of an object with these entries. */
export function objectOf(entries: readonly Entry[]): string {
  return `{${entries.map(({ key, value }) => `${JSON.stringify(key)}:${value}`).join(",")}}`;
}

/** The entries of the object that comes next in a text. */
export function entriesOf(
  text: string,
  reader: i64[],
  valueOf: (text: string, reader: i64[]) => string,
): Entry[] {
  const entries: Entry[] = [];
  jsonReadEnter(text, reader);
  while (jsonReadMore(text, reader) === HAS_MORE) {
    const key = jsonReadKey(text, reader);
    entries.push({ key, value: valueOf(text, reader) });
  }
  return entries;
}

/** `text` with the keys of each object in order. */
function sorted(text: string): string {
  const reader: i64[] = [];
  jsonReadOpen(text, reader);
  return sortedNext(text, reader);
}

function sortedNext(text: string, reader: i64[]): string {
  const kind = jsonReadNext(text, reader);
  if (kind === OBJECT) {
    const entries = entriesOf(text, reader, sortedNext);
    return objectOf(entries.sort((a, b) => a.key < b.key ? -1 : a.key > b.key ? 1 : 0));
  }
  if (kind !== LIST) {
    return jsonReadRaw(text, reader);
  }
  const values: string[] = [];
  jsonReadEnter(text, reader);
  while (jsonReadMore(text, reader) === HAS_MORE) {
    values.push(sortedNext(text, reader));
  }
  return `[${values.join(",")}]`;
}
