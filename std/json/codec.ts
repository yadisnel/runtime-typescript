// The codecs: a type with other names in the text, values for the fields that are missing and fields that are not
// written. What an option says is worked out once, when the codec is made.

import type { Bytes } from "rt:bytes";
import { err, ok, type Result } from "rt:result";

import { ValidationError } from "../web/validation_errors.ts";
import { type Fields, parsed, textOf } from "./decode.ts";
import { type Entry, entriesOf, objectOf } from "./encode.ts";
import { fieldNames, jsonReadNext, jsonReadOpen, jsonReadRaw } from "./native.ts";
import { OBJECT } from "./value.ts";

type Case = "camel" | "snake" | "kebab" | "pascal";

/** How the fields of a type are written in JSON. */
export interface CodecOptions<T> {
  /** The names of some fields in the text. They come before `case`. */
  readonly rename?: Partial<Record<keyof T & string, string>>;
  /** How the names of the other fields are written in the text. */
  readonly case?: Case;
  /** The fields that `stringify` leaves out. */
  readonly skip?: readonly (keyof T & string)[];
  /** The values of the fields that a text does not have. */
  readonly defaults?: Partial<T>;
  /** Whether a field that the type does not have is an error. It is ignored when nothing is said. */
  readonly unknownFields?: "ignore" | "error";
}

/**
 * Reads and writes the JSON of one type, with the code that the compiler makes for it.
 * @example
 * ```ts
 * interface User { id: number; name: string }
 * const users = new Codec<User>({});
 * const user = users.parse('{"id":1,"name":"Ada"}');
 * console.log(user.name); // Ada
 * console.log(users.stringify(user)); // {"id":1,"name":"Ada"}
 * ```
 */
export class Codec<T> {
  readonly #fields: Fields;
  /** The name in the text of each field. */
  readonly #names: Map<string, string>;
  readonly #skip: Set<string>;
  /** The entries of the values of the missing fields, without the braces. */
  readonly #defaults: string;

  constructor(options: CodecOptions<T>) {
    this.#names = namesOf(fieldNames<T>(), options);
    this.#skip = new Set<string>(options.skip ?? []);
    this.#fields = {
      names: [...this.#names.values()].map(escapedName).join("\n"),
      isStrict: options.unknownFields === "error",
      pointers: new Map(
        [...this.#names].map(([field, name]) => [pointerOf(field), pointerOf(name)]),
      ),
    };
    const { defaults } = options;
    const text = defaults === undefined ? "{}" : this.#renamed(JSON.stringify(defaults), []);
    this.#defaults = text.slice(1, -1);
  }

  parse(text: string | Bytes): T {
    const source = textOf(text);
    if (this.#defaults === "") {
      return parsed<T>(source, this.#fields);
    }
    try {
      return parsed<T>(withDefaults(source, this.#defaults), this.#fields);
    } catch (error) {
      if (error instanceof SyntaxError) {
        // Its line and its column are those of the text that was given.
        return parsed<T>(source, this.#fields);
      }
      throw error;
    }
  }

  tryParse(text: string | Bytes): Result<T, ValidationError | SyntaxError> {
    try {
      return ok(this.parse(text));
    } catch (error) {
      if (error instanceof ValidationError || error instanceof SyntaxError) {
        return err(error);
      }
      throw error;
    }
  }

  stringify(value: T): string {
    return this.#renamed(JSON.stringify(value), [...this.#skip]);
  }

  /** `text`, the one of an object, with the names of the codec and without the fields `skipped`. */
  #renamed(text: string, skipped: readonly string[]): string {
    const reader: i64[] = [];
    jsonReadOpen(text, reader);
    if (jsonReadNext(text, reader) !== OBJECT) {
      return text;
    }
    const kept = entriesOf(text, reader, rawOf).filter(({ key }) => !skipped.includes(key));
    return objectOf(
      kept.map(({ key, value }): Entry => ({ key: this.#names.get(key) ?? key, value })),
    );
  }
}

/** The text of the next value, as it is written. */
function rawOf(text: string, reader: i64[]): string {
  return jsonReadRaw(text, reader);
}

/** The text of an object with the entries `defaults` before its own: the last value of a key is the one that counts. */
function withDefaults(text: string, defaults: string): string {
  const start = text.search(/\S/);
  if (text[start] !== "{") {
    return text;
  }
  const rest = text.slice(start + 1);
  const comma = rest.trimStart().startsWith("}") ? "" : ",";
  return `{${defaults}${comma}${rest}`;
}

/** The names in the text of the fields `fields`, as `fieldNames` gives them. */
function namesOf<T>(fields: string, options: CodecOptions<T>): Map<string, string> {
  const renamed = new Map<string, string>();
  for (const [field, name] of Object.entries(options.rename ?? {})) {
    if (typeof name === "string") {
      renamed.set(field, name);
    }
  }
  const names = new Map<string, string>();
  const taken = new Set<string>();
  for (const line of fields === "" ? [] : fields.split("\n")) {
    const field = line.replace(/\\(.)/g, (_, escaped: string) => escaped === "n" ? "\n" : escaped);
    const name = renamed.get(field) ?? inCase(field, options.case);
    if (taken.has(name)) {
      const error = new TypeError(`Two fields of the codec have the name "${name}"`);
      error.code = "ERR_JSON_CODEC";
      throw error;
    }
    taken.add(name);
    names.set(field, name);
  }
  return names;
}

/** The JSON pointer (RFC 6901) of the field `name` of the whole value. */
function pointerOf(name: string): string {
  return `/${name.replaceAll("~", "~0").replaceAll("/", "~1")}`;
}

/** `name` as `jsonReadPlace` of the runtime takes it. */
function escapedName(name: string): string {
  return name.replaceAll("\\", "\\\\").replaceAll("\n", "\\n");
}

/** `name` with its words written as `style` says. An `_` at the start stays. */
function inCase(name: string, style: Case | undefined): string {
  if (style === undefined) {
    return name;
  }
  const start = name.length - name.replace(/^_+/, "").length;
  const words = name
    .slice(start)
    .replace(/([a-z\d])([A-Z])/g, "$1_$2")
    .replace(/([A-Z])([A-Z][a-z])/g, "$1_$2")
    .toLowerCase()
    .split(/[_-]+/);
  return `${name.slice(0, start)}${joined(words, style)}`;
}

function joined(words: string[], style: Case): string {
  if (style === "snake") {
    return words.join("_");
  }
  if (style === "kebab") {
    return words.join("-");
  }
  return words
    .map((word, index) =>
      style === "camel" && index === 0 ? word : `${word.slice(0, 1).toUpperCase()}${word.slice(1)}`)
    .join("");
}
