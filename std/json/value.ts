// The tree of a JSON text whose type the program does not know.

import { jsonObject } from "../lang/native.ts";
import {
  jsonReadEnd,
  jsonReadEnter,
  jsonReadKey,
  jsonReadMore,
  jsonReadNext,
  jsonReadOpen,
  jsonReadRaw,
  jsonReadText,
} from "./native.ts";

/** Any value of JSON. */
export type JsonValue = null | boolean | f64 | string | JsonValue[] | JsonObject;

/** The kinds that `jsonReadNext` tells. */
const NULL: i64 = 1;
const BOOLEAN: i64 = 2;
const TEXT: i64 = 4;
export const LIST: i64 = 5;
export const OBJECT: i64 = 6;
/** What `jsonReadMore` says when there is another entry. */
export const HAS_MORE: i64 = 1;

/**
 * An object of a JSON text, with its keys in the order they are written.
 * @example
 * ```ts
 * const value = new JsonObject(new Map<string, JsonValue>([["id", 1], ["name", "Ada"]]));
 * console.log(value.keys().join()); // id,name
 * console.log(value.has("age")); // false
 * ```
 */
export class JsonObject {
  readonly #members: Map<string, JsonValue>;

  constructor(members: Map<string, JsonValue> = new Map<string, JsonValue>()) {
    this.#members = members;
  }

  get size(): i64 {
    let count: i64 = 0;
    for (const _ of this.#members.keys()) {
      count += 1;
    }
    return count;
  }

  get(k: string): JsonValue | undefined {
    return this.#members.get(k);
  }

  has(k: string): boolean {
    return this.#members.has(k);
  }

  keys(): string[] {
    return [...this.#members.keys()];
  }

  entries(): [string, JsonValue][] {
    return [...this.#members.entries()];
  }

  /** The object that `JSON.stringify` writes. */
  toJSON(): unknown {
    const [values, made]: [unknown[], unknown[]] = [[], []];
    for (const value of this.#members.values()) {
      values.push(value);
    }
    jsonObject(this.keys(), values, made);
    return made[0];
  }
}

/** The tree of `text`. */
export function valueOf(text: string): JsonValue {
  const reader: i64[] = [];
  jsonReadOpen(text, reader);
  const value = nextValue(text, reader);
  jsonReadEnd(text, reader);
  return value;
}

function nextValue(text: string, reader: i64[]): JsonValue {
  const kind = jsonReadNext(text, reader);
  if (kind === OBJECT) {
    return new JsonObject(membersOf(text, reader));
  }
  if (kind === LIST) {
    return listOf(text, reader);
  }
  if (kind === TEXT) {
    return jsonReadText(text, reader);
  }
  const written = jsonReadRaw(text, reader);
  if (kind === NULL) {
    return null;
  }
  // A number over the largest one is `Infinity`, as in `JSON.parse`.
  return kind === BOOLEAN ? written === "true" : Number(written);
}

function listOf(text: string, reader: i64[]): JsonValue[] {
  const values: JsonValue[] = [];
  jsonReadEnter(text, reader);
  while (jsonReadMore(text, reader) === HAS_MORE) {
    values.push(nextValue(text, reader));
  }
  return values;
}

/** The members of an object: a repeated key keeps its first place and its last value. */
function membersOf(text: string, reader: i64[]): Map<string, JsonValue> {
  const members = new Map<string, JsonValue>();
  jsonReadEnter(text, reader);
  while (jsonReadMore(text, reader) === HAS_MORE) {
    const key = jsonReadKey(text, reader);
    members.set(key, nextValue(text, reader));
  }
  return members;
}

export function areEqual(a: JsonValue, b: JsonValue): boolean {
  if (Array.isArray(a)) {
    return Array.isArray(b) && a.length === b.length && areListsEqual(a, b);
  }
  if (a instanceof JsonObject) {
    return b instanceof JsonObject && a.size === b.size && a.entries().every(([key, value]) => {
          const other = b.get(key);
          return other !== undefined && areEqual(value, other);
        });
  }
  return a === b;
}

function areListsEqual(a: JsonValue[], b: JsonValue[]): boolean {
  for (const [index, value] of a.entries()) {
    const other = b[index];
    if (other === undefined || !areEqual(value, other)) {
      return false;
    }
  }
  return true;
}

/** `target` with the changes of `patch` (RFC 7396). Neither of them changes. */
export function merged(target: JsonValue, patch: JsonValue): JsonValue {
  if (!(patch instanceof JsonObject)) {
    return patch;
  }
  const members = new Map<string, JsonValue>(target instanceof JsonObject ? target.entries() : []);
  for (const [key, value] of patch.entries()) {
    if (value === null) {
      members.delete(key);
    } else {
      members.set(key, merged(members.get(key) ?? null, value));
    }
  }
  return new JsonObject(members);
}

/** What `path`, a JSON pointer (RFC 6901), leads to in `value`. */
export function pointed(value: JsonValue, path: string): JsonValue | undefined {
  if (path === "") {
    return value;
  }
  const [first, ...steps] = path.split("/");
  if (first !== "") {
    return undefined;
  }
  let found: JsonValue | undefined = value;
  for (const step of steps) {
    found = found === undefined ? undefined : memberOf(found, unescaped(step));
  }
  return found;
}

/** A step of a pointer without its escapes: `~1` is `/` and `~0` is `~`. */
function unescaped(step: string): string {
  return step.replaceAll("~1", "/").replaceAll("~0", "~");
}

function memberOf(value: JsonValue, name: string): JsonValue | undefined {
  if (value instanceof JsonObject) {
    return value.get(name);
  }
  // A position has no zeros before it.
  return Array.isArray(value) && /^(?:0|[1-9]\d*)$/.test(name) ? value[Number(name)] : undefined;
}
