// `Headers`: the names in lower case with their values, in the order they were added.
import { Iterator } from "../lang/iterator.ts";
import { elementAt } from "../lang/native.ts";
import type { Fields } from "./native.ts";

/** The only header whose values never join. */
const SET_COOKIE = "set-cookie";
const SEPARATOR = ", ";
/** The characters of a name of RFC 9110 that are no letters nor digits. */
const MARKS = "!#$%&'*+-.^_`|~";

function isWithin(code: number, first: number, last: number): boolean {
  return code >= first && code <= last;
}

/** Whether `code` is one of the characters of a name of RFC 9110. */
function isTokenCode(code: number): boolean {
  return isWithin(code, 0x61, 0x7a) ||
    isWithin(code, 0x41, 0x5a) ||
    isWithin(code, 0x30, 0x39) ||
    MARKS.includes(String.fromCharCode(code));
}

/** Whether `text` can be the name of a header or a method. */
export function isToken(text: string): boolean {
  for (let place = 0; place < text.length; place += 1) {
    if (!isTokenCode(text.charCodeAt(place))) {
      return false;
    }
  }
  return text !== "";
}

function nameOf(name: string): string {
  if (!isToken(name)) {
    throw new TypeError(`'${name}' is an invalid header name`);
  }
  return name.toLowerCase();
}

/** A space, a tab or one of the ends of a line. */
function isBlank(code: number): boolean {
  return code === 0x20 || code === 0x09 || code === 0x0a || code === 0x0d;
}

/** `value` without the blanks around it. A header holds bytes: no character is past U+00FF, nor ends the line. */
function valueOf(name: string, value: string): string {
  let start = 0;
  let end = value.length;
  while (start < end && isBlank(value.charCodeAt(start))) {
    start += 1;
  }
  while (end > start && isBlank(value.charCodeAt(end - 1))) {
    end -= 1;
  }
  for (let place = start; place < end; place += 1) {
    const code = value.charCodeAt(place);
    if (code > 0xff || code === 0 || code === 0x0a || code === 0x0d) {
      throw new TypeError(`The value of the header '${name}' has a character that no header has`);
    }
  }
  return value.slice(start, end);
}

/** Goes over the headers in the order of their names, those added on the way included. */
abstract class Listed<T> extends Iterator<T> {
  private place = 0;

  constructor(private readonly headers: Headers) {
    super();
  }

  /** What the iterator gives of a header. */
  protected abstract read(entry: [string, string]): T;

  override get [Symbol.toStringTag](): string {
    return "Headers Iterator";
  }

  override next(): IteratorResult<T, undefined> {
    const list = this.headers.sorted$();
    const place = this.place;
    if (place >= list.length) {
      return { done: true, value: undefined };
    }
    this.place += 1;
    return { done: false, value: this.read(elementAt(list, place)) };
  }
}

class Entries extends Listed<[string, string]> {
  protected override read(entry: [string, string]): [string, string] {
    return entry;
  }
}

class Names extends Listed<string> {
  protected override read([name]: [string, string]): string {
    return name;
  }
}

class Values extends Listed<string> {
  protected override read([, value]: [string, string]): string {
    return value;
  }
}

/**
 * The headers of a request or of an answer.
 * @example
 * ```ts
 * const headers = new Headers({ "Content-Type": "text/plain" });
 * console.log(headers.get("content-type")); // text/plain
 * ```
 */
export class Headers {
  #names: string[] = [];
  #values: string[] = [];
  /** Whether nothing may change them. A copy may change. */
  #isFixed = false;

  constructor(init?: [string, string][] | Fields | Headers) {
    if (init === undefined) {
      return;
    }
    if (init instanceof Headers) {
      this.#names = [...init.#names];
      this.#values = [...init.#values];
    } else if (Array.isArray(init)) {
      for (const [name, value] of init) {
        this.append(name, value);
      }
    } else {
      for (const [name, value] of Object.entries(init)) {
        this.append(name, value);
      }
    }
  }

  get [Symbol.toStringTag](): string {
    return "Headers";
  }

  append(name: string, value: string): void {
    const key = nameOf(name);
    const given = valueOf(name, value);
    this.#check();
    this.#values.push(given);
    this.#names.push(key);
  }

  delete(name: string): void {
    const key = nameOf(name);
    this.#check();
    this.#remove(key, 0);
  }

  get(name: string): string | null {
    const key = nameOf(name);
    const values: string[] = [];
    for (let place = 0; place < this.#names.length; place += 1) {
      if (elementAt(this.#names, place) === key) {
        values.push(elementAt(this.#values, place));
      }
    }
    return values.length === 0 ? null : values.join(SEPARATOR);
  }

  getSetCookie(): string[] {
    const cookies: string[] = [];
    for (let place = 0; place < this.#names.length; place += 1) {
      if (elementAt(this.#names, place) === SET_COOKIE) {
        cookies.push(elementAt(this.#values, place));
      }
    }
    return cookies;
  }

  has(name: string): boolean {
    return this.#names.includes(nameOf(name));
  }

  set(name: string, value: string): void {
    const key = nameOf(name);
    const given = valueOf(name, value);
    this.#check();
    const first = this.#names.indexOf(key);
    if (first < 0) {
      this.#names.push(key);
      this.#values.push(given);
      return;
    }
    this.#values[first] = given;
    this.#remove(key, first + 1);
  }

  forEach(visit: (value: string, key: string, parent: Headers) => void): void {
    for (const [name, value] of this) {
      visit(value, name, this);
    }
  }

  entries(): Iterator<[string, string]> {
    return new Entries(this);
  }

  keys(): Iterator<string> {
    return new Names(this);
  }

  values(): Iterator<string> {
    return new Values(this);
  }

  [Symbol.iterator](): Iterator<[string, string]> {
    return this.entries();
  }

  #check(): void {
    if (this.#isFixed) {
      throw new TypeError("The headers of this response do not change");
    }
  }

  get isFixed$(): boolean {
    return this.#isFixed;
  }

  /** From now on nothing changes them. */
  fix$(): void {
    this.#isFixed = true;
  }

  /** Takes out the headers with the name `key` from the place `from` on. */
  #remove(key: string, from: number): void {
    const names: string[] = [];
    const values: string[] = [];
    for (let place = 0; place < this.#names.length; place += 1) {
      const name = elementAt(this.#names, place);
      if (place < from || name !== key) {
        names.push(name);
        values.push(elementAt(this.#values, place));
      }
    }
    this.#names = names;
    this.#values = values;
  }

  /** Each name once with its values joined, and each cookie apart, in the order of the names. */
  sorted$(): [string, string][] {
    const list: [string, string][] = [];
    for (const name of [...new Set(this.#names)].sort()) {
      if (name === SET_COOKIE) {
        for (const cookie of this.getSetCookie()) {
          list.push([name, cookie]);
        }
      } else {
        list.push([name, this.get(name) ?? ""]);
      }
    }
    return list;
  }
}
