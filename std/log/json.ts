// The values of an entry as JSON. An entry is written whatever its fields have: what JSON has no
// text for gets one that says what it was.

import { propertyOf, toJsonValue } from "../lang/native.ts";
import { masked } from "./secrets.ts";

const REDACTED = '"[redacted]"';
const CYCLE = '"[cycle]"';
const TOO_DEEP = '"[...]"';
/** The levels of objects that are written. */
const MAX_DEPTH = 16;

/** What is written of a value whose code failed when it was asked for it. */
/** A text that the program did not write as one, in quotes. */
function quoted(text: string): string {
  return JSON.stringify(masked(text));
}

function failed(error: unknown): string {
  return `[${error instanceof Error ? `${error.name}: ${error.message}` : "error"}]`;
}

function readOf(object: object, name: string): unknown {
  try {
    return propertyOf(object, name);
  } catch (error) {
    return failed(error);
  }
}

/** The values of the properties of `object`, in the order of `names`. One whose getter throws has a text with its error. */
export function valuesOf(object: object, names: readonly string[]): unknown[] {
  try {
    return Object.values(object);
  } catch {
    return names.map((name) => readOf(object, name));
  }
}

/** Writes the values of one entry. */
export class ValueWriter {
  /** The objects being written, the outermost first. */
  readonly #open: object[] = [];
  /** The names of the fields that are not shown, in lower case. */
  readonly #hidden: ReadonlySet<string>;

  constructor(hidden: ReadonlySet<string>) {
    this.#hidden = hidden;
  }

  /** The value of a field with a name. */
  field(name: string, value: unknown): string {
    return this.#hidden.has(name.toLowerCase()) ? REDACTED : this.value(value);
  }

  value(value: unknown): string {
    const held = value;
    if (typeof value === "string") {
      return quoted(value);
    }
    if (typeof value === "number") {
      // An integer of 64 bits may have digits that a `number` does not.
      return Number.isFinite(value) ? String(held) : `"${value}"`;
    }
    if (typeof value === "boolean" || typeof value === "bigint" || value === null) {
      return String(value);
    }
    if (typeof value === "object") {
      return this.#object(value);
    }
    return typeof value === "function" ? '"[function]"' : quoted(String(value));
  }

  #object(value: object): string {
    if (this.#open.includes(value)) {
      return CYCLE;
    }
    if (this.#open.length >= MAX_DEPTH) {
      return TOO_DEEP;
    }
    this.#open.push(value);
    try {
      return this.#held(value);
    } catch (error) {
      return quoted(failed(error));
    } finally {
      this.#open.pop();
    }
  }

  #held(value: object): string {
    if (value instanceof Date) {
      return Number.isNaN(value.getTime()) ? "null" : `"${value.toISOString()}"`;
    }
    if (value instanceof Error) {
      return this.#error(value);
    }
    if (value instanceof ArrayBuffer || ArrayBuffer.isView(value)) {
      return `"[${value.byteLength} bytes]"`;
    }
    if (Array.isArray(value)) {
      const values: readonly unknown[] = value;
      return `[${values.map((item) => this.value(item)).join(",")}]`;
    }
    if (value instanceof Set) {
      const values: unknown[] = [...value.values()];
      return `[${values.map((item) => this.value(item)).join(",")}]`;
    }
    if (value instanceof Map) {
      const keys = [...value.keys()].map((key) => String(key));
      return this.#fields(keys, [...value.values()]);
    }
    if (value instanceof RegExp) {
      return quoted(String(value));
    }
    const given = toJsonValue(value, "");
    if (given !== value) {
      return this.value(given);
    }
    const names = Object.keys(value);
    return this.#fields(names, valuesOf(value, names));
  }

  #fields(names: readonly string[], values: readonly unknown[]): string {
    const parts: string[] = [];
    for (const [at, name] of names.entries()) {
      const value = values[at];
      if (value !== undefined) {
        parts.push(`${quoted(name)}:${this.field(name, value)}`);
      }
    }
    return `{${parts.join(",")}}`;
  }

  #error(error: Error): string {
    return this.#fields(
      ["name", "message", "code", "stack", "cause", "errors"],
      [
        error.name,
        error.message,
        error.code,
        error.stack,
        error.cause,
        error instanceof AggregateError ? error.errors : undefined,
      ],
    );
  }
}
