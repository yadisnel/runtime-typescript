// `JSON` (`contracts/language/api-json.md`). The runtime reads a text and makes its value.

import {
  elementAt,
  integer,
  jsonElement,
  jsonIndent,
  jsonObject,
  jsonParse,
  propertyOf,
  toJsonText,
  toJsonValue,
} from "./native.ts";

type Reviver = (key: string, value: unknown) => unknown;
type Replacer = (key: string, value: unknown) => unknown;
type Names = readonly (string | number)[];

/** How many characters `space` gives at most to each level. */
const MAX_INDENT = 10;

export function parse(text: string): unknown {
  const made: unknown[] = [];
  jsonParse(text, made);
  return elementAt(made, 0);
}

export function parse$2(text: string, reviver: Reviver | undefined): unknown {
  const value = parse(text);
  return reviver === undefined ? value : revived("", value, reviver);
}

/** `JSON.parse` as a value that a program holds. */
export function parse$value(text: string, reviver?: Reviver): unknown {
  return parse$2(text, reviver);
}

/** What `reviver` makes of `value`, after what it holds. */
function revived(key: string, value: unknown, reviver: Reviver): unknown {
  if (Array.isArray(value)) {
    const list: unknown[] = value;
    for (let index = 0; index < list.length; index += 1) {
      list[index] = revived(`${index}`, elementAt(list, index), reviver);
    }
    return reviver(key, list);
  }
  if (typeof value !== "object" || value === null) {
    return reviver(key, value);
  }
  const names = Object.keys(value);
  const values: unknown[] = Object.values(value);
  const kept: string[] = [];
  const held: unknown[] = [];
  for (let index = 0; index < names.length; index += 1) {
    const name = elementAt(names, index);
    const made = revived(name, elementAt(values, index), reviver);
    if (made !== undefined) {
      kept.push(name);
      held.push(made);
    }
  }
  const object: unknown[] = [];
  jsonObject(kept, held, object);
  return reviver(key, elementAt(object, 0));
}

export function stringify<Self>(value: Self): string {
  return known(toJsonText(value));
}

export function stringify$2<Self>(
  value: Self,
  replacer: Replacer | Names | null | undefined,
): string {
  return known(replaced(value, replacer));
}

export function stringify$3<Self>(
  value: Self,
  replacer: Replacer | Names | null | undefined,
  space: string | number | null | undefined,
): string {
  const text = known(replaced(value, replacer));
  const indent = indentOf(space);
  return indent === "" ? text : jsonIndent(text, indent);
}

/** `JSON.stringify` as a value that a program holds. */
export function stringify$value(
  value: unknown,
  replacer?: Replacer | Names | null,
  space?: string | number,
): string {
  return stringify$3(value, replacer, space);
}

/** `text`, which a function, a symbol and `undefined` do not have. */
function known(text: string | undefined): string {
  if (text === undefined) {
    const error = new TypeError("The value has no JSON text");
    error.code = "ERR_JSON_NO_TEXT";
    throw error;
  }
  return text;
}

/** The text of `value`, with the values or the names that `replacer` gives. */
function replaced<Of>(value: Of, replacer: Replacer | Names | null | undefined):
  | string
  | undefined {
  if (replacer === null || replacer === undefined) {
    return toJsonText(value);
  }
  const first = toJsonValue(value, "");
  if (typeof replacer === "function") {
    return new Writer(replacer, undefined).written(replacer("", first));
  }
  return new Writer(undefined, namesOf(replacer)).written(first);
}

/** What goes before an entry for each level it is in. */
function indentOf(space: string | number | null | undefined): string {
  if (typeof space === "string") {
    return space.slice(0, MAX_INDENT);
  }
  if (typeof space !== "number") {
    return "";
  }
  const width = integer(space);
  return " ".repeat(width < 0 ? 0 : width > MAX_INDENT ? MAX_INDENT : width);
}

/** The names of the properties to write, each one once. */
function namesOf(list: Names): string[] {
  const names: string[] = [];
  for (const name of list) {
    const text = `${name}`;
    if (!names.includes(text)) {
      names.push(text);
    }
  }
  return names;
}

/** Writes a value whose properties a function changes or a list chooses. */
class Writer {
  #replacer: Replacer | undefined;
  #names: string[] | undefined;
  /** The objects whose text has not ended. */
  #open: object[] = [];

  constructor(replacer: Replacer | undefined, names: string[] | undefined) {
    this.#replacer = replacer;
    this.#names = names;
  }

  /** The text of `value`, which has gone through its `toJSON` and the function. */
  written(value: unknown): string | undefined {
    if (typeof value !== "object" || value === null) {
      return toJsonText(value);
    }
    if (this.#open.includes(value)) {
      const error = new TypeError("The value holds itself, and JSON has no way to write it");
      error.code = "ERR_JSON_CYCLE";
      throw error;
    }
    this.#open.push(value);
    const object: object = value;
    const text = Array.isArray(value) ? this.#list(object, value.length) : this.#object(object);
    this.#open.pop();
    return text;
  }

  /** The text of a list that had `length` elements: a `toJSON` may change them while it is written. */
  #list(list: object, length: number): string {
    const parts: string[] = [];
    for (let index = 0; index < length; index += 1) {
      const made: unknown[] = [];
      jsonElement(list, index, made);
      parts.push(this.#held(`${index}`, elementAt(made, 0)) ?? "null");
    }
    return `[${parts.join(",")}]`;
  }

  #object(object: object): string {
    const parts: string[] = [];
    for (const name of this.#names ?? Object.keys(object)) {
      const text = this.#held(name, propertyOf(object, name));
      if (text !== undefined) {
        parts.push(`${toJsonText(name) ?? ""}:${text}`);
      }
    }
    return `{${parts.join(",")}}`;
  }

  #held(key: string, value: unknown): string | undefined {
    const given = toJsonValue(value, key);
    const replacer = this.#replacer;
    return this.written(replacer === undefined ? given : replacer(key, given));
  }
}
