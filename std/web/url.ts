// `URL` and `URLSearchParams`. A URL is its own text, whose parts are pieces of it, and the search
// parameters are a list with each name and its value. The runtime reads and changes the texts.
import { Iterator } from "../lang/iterator.ts";
import { elementAt, stringSlice, stringToWellFormed } from "../lang/native.ts";
import {
  type Fields,
  formPairs,
  formText,
  urlOrigin,
  urlParse,
  urlPlaces,
  urlSet,
} from "./native.ts";

/** The parts of a URL, by their place in what `urlPlaces` gives. */
const PROTOCOL = 0;
const USERNAME = 1;
const PASSWORD = 2;
const HOST = 3;
const HOSTNAME = 4;
const PORT = 5;
const PATHNAME = 6;
const SEARCH = 7;
const HASH = 8;
/** The query as `URLSearchParams` writes it, which needs no encoding. */
const QUERY = 9;

function invalid(): TypeError {
  const error = new TypeError("Invalid URL");
  error.code = "ERR_INVALID_URL";
  return error;
}

/** The text of the URL, or an empty one. */
function read(url: string | URL, base: string | URL | undefined): string {
  const text = typeof url === "string" ? url : url.href;
  if (base === undefined) {
    return urlParse(text, "", false);
  }
  return urlParse(text, typeof base === "string" ? base : base.href, true);
}

/**
 * An address and its parts.
 * @example
 * ```ts
 * const url = new URL("../b?page=2", "https://example.com/shop/a/");
 * console.log(url.href); // https://example.com/shop/b?page=2
 * console.log(url.searchParams.get("page")); // 2
 * ```
 */
export class URL {
  #href: string;
  /** The ends of the parts, once one is read. */
  #places: number[] | undefined;
  #params: URLSearchParams | undefined;

  constructor(url: string | URL, base?: string | URL) {
    this.#href = read(url, base);
    if (this.#href === "") {
      throw invalid();
    }
  }

  get [Symbol.toStringTag](): string {
    return "URL";
  }

  static canParse(url: string | URL, base?: string | URL): boolean {
    return read(url, base) !== "";
  }

  static parse(url: string | URL, base?: string | URL): URL | null {
    const href = read(url, base);
    return href === "" ? null : new URL(href);
  }

  get href(): string {
    return this.#href;
  }

  set href(value: string) {
    const href = urlParse(value, "", false);
    if (href === "") {
      throw invalid();
    }
    this.#change(href);
  }

  get origin(): string {
    return urlOrigin(this.#href);
  }

  get protocol(): string {
    return this.#part(PROTOCOL);
  }

  set protocol(value: string) {
    this.#set(PROTOCOL, value);
  }

  get username(): string {
    return this.#part(USERNAME);
  }

  set username(value: string) {
    this.#set(USERNAME, value);
  }

  get password(): string {
    return this.#part(PASSWORD);
  }

  set password(value: string) {
    this.#set(PASSWORD, value);
  }

  get host(): string {
    return this.#part(HOST);
  }

  set host(value: string) {
    this.#set(HOST, value);
  }

  get hostname(): string {
    return this.#part(HOSTNAME);
  }

  set hostname(value: string) {
    this.#set(HOSTNAME, value);
  }

  get port(): string {
    return this.#part(PORT);
  }

  set port(value: string) {
    this.#set(PORT, value);
  }

  get pathname(): string {
    return this.#part(PATHNAME);
  }

  set pathname(value: string) {
    this.#set(PATHNAME, value);
  }

  get search(): string {
    return this.#part(SEARCH);
  }

  set search(value: string) {
    this.#set(SEARCH, value);
  }

  get hash(): string {
    return this.#part(HASH);
  }

  set hash(value: string) {
    this.#set(HASH, value);
  }

  get searchParams(): URLSearchParams {
    if (this.#params !== undefined) {
      return this.#params;
    }
    const params = new URLSearchParams(this.search);
    this.#params = params;
    params.belongTo$(this);
    return params;
  }

  /** Takes the text of its parameters, which have changed. */
  query$(text: string): void {
    this.#href = urlSet(this.#href, QUERY, text);
    this.#places = undefined;
  }

  toString(): string {
    return this.#href;
  }

  toJSON(): string {
    return this.#href;
  }

  #part(part: number): string {
    const places = this.#places ?? urlPlaces(this.#href);
    this.#places = places;
    return stringSlice(this.#href, elementAt(places, 2 * part), elementAt(places, 2 * part + 1));
  }

  #set(part: number, value: string): void {
    this.#change(urlSet(this.#href, part, value));
  }

  #change(href: string): void {
    this.#href = href;
    this.#places = undefined;
    this.#params?.read$(this.search);
  }
}

/** `text` as the parameters keep it. */
function wellFormed(text: string | undefined): string | undefined {
  return text === undefined ? undefined : stringToWellFormed(text);
}

/** Goes over the parameters, those added on the way included. */
abstract class Params<T> extends Iterator<T> {
  private place = 0;

  constructor(private readonly params: URLSearchParams) {
    super();
  }

  /** What the iterator gives of a parameter. */
  protected abstract read(name: string, value: string): T;

  override get [Symbol.toStringTag](): string {
    return "URLSearchParams Iterator";
  }

  override next(): IteratorResult<T, undefined> {
    const pairs = this.params.pairs$();
    const place = this.place;
    if (place >= pairs.length) {
      return { done: true, value: undefined };
    }
    this.place += 2;
    return { done: false, value: this.read(elementAt(pairs, place), elementAt(pairs, place + 1)) };
  }
}

class Entries extends Params<[string, string]> {
  protected override read(name: string, value: string): [string, string] {
    return [name, value];
  }
}

class Names extends Params<string> {
  protected override read(name: string): string {
    return name;
  }
}

class Values extends Params<string> {
  protected override read(_name: string, value: string): string {
    return value;
  }
}

/**
 * The parameters of an address.
 * @example
 * ```ts
 * const query = new URLSearchParams({ q: "red shoes" });
 * query.append("page", "2");
 * console.log(query.toString()); // q=red+shoes&page=2
 * ```
 */
export class URLSearchParams {
  /** Each name and, after it, its value. */
  #pairs: string[] = [];
  /** The URL that has them. It is no function that changes it, which `comptime` could not write in the executable. */
  #url: URL | undefined;

  constructor(init?: string[][] | [string, string][] | Fields | string | URLSearchParams) {
    if (init === undefined) {
      return;
    }
    if (typeof init === "string") {
      this.read$(init);
    } else if (init instanceof URLSearchParams) {
      this.#pairs = [...init.#pairs];
    } else if (Array.isArray(init)) {
      for (const pair of init) {
        const [name, value] = pair;
        if (pair.length !== 2 || name === undefined || value === undefined) {
          throw new TypeError("Each query pair must be an iterable [name, value] tuple");
        }
        this.append(name, value);
      }
    } else {
      for (const [name, value] of Object.entries(init)) {
        this.set(name, value);
      }
    }
  }

  get [Symbol.toStringTag](): string {
    return "URLSearchParams";
  }

  get size(): number {
    return this.#pairs.length / 2;
  }

  append(name: string, value: string): void {
    this.#pairs.push(stringToWellFormed(name), stringToWellFormed(value));
    this.#tell();
  }

  delete(name: string, value?: string): void {
    const key = stringToWellFormed(name);
    const only = wellFormed(value);
    const kept: string[] = [];
    for (let place = 0; place < this.#pairs.length; place += 2) {
      if (!this.#is(place, key, only)) {
        kept.push(elementAt(this.#pairs, place), elementAt(this.#pairs, place + 1));
      }
    }
    this.#pairs = kept;
    this.#tell();
  }

  get(name: string): string | null {
    const place = this.#placeOf(name, undefined);
    return place < 0 ? null : elementAt(this.#pairs, place + 1);
  }

  getAll(name: string): string[] {
    const key = stringToWellFormed(name);
    const values: string[] = [];
    for (let place = 0; place < this.#pairs.length; place += 2) {
      if (this.#is(place, key, undefined)) {
        values.push(elementAt(this.#pairs, place + 1));
      }
    }
    return values;
  }

  has(name: string, value?: string): boolean {
    return this.#placeOf(name, value) >= 0;
  }

  set(name: string, value: string): void {
    const first = this.#placeOf(name, undefined);
    if (first < 0) {
      this.append(name, value);
      return;
    }
    const key = elementAt(this.#pairs, first);
    const kept: string[] = [];
    for (let place = 0; place < this.#pairs.length; place += 2) {
      if (place === first) {
        kept.push(elementAt(this.#pairs, place), stringToWellFormed(value));
      } else if (!this.#is(place, key, undefined)) {
        kept.push(elementAt(this.#pairs, place), elementAt(this.#pairs, place + 1));
      }
    }
    this.#pairs = kept;
    this.#tell();
  }

  /** The order is that of the UTF-16 units of the names, and equal names stay as they were. */
  sort(): void {
    const places: number[] = [];
    for (let place = 0; place < this.#pairs.length; place += 2) {
      places.push(place);
    }
    places.sort((a, b) => {
      const one = elementAt(this.#pairs, a);
      const other = elementAt(this.#pairs, b);
      if (one === other) {
        return 0;
      }
      return one < other ? -1 : 1;
    });
    const sorted: string[] = [];
    for (const place of places) {
      sorted.push(elementAt(this.#pairs, place), elementAt(this.#pairs, place + 1));
    }
    this.#pairs = sorted;
    this.#tell();
  }

  toString(): string {
    return formText(this.#pairs);
  }

  forEach(visit: (value: string, key: string, parent: URLSearchParams) => void): void {
    for (let place = 0; place < this.#pairs.length; place += 2) {
      visit(elementAt(this.#pairs, place + 1), elementAt(this.#pairs, place), this);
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

  /** Each name and, after it, its value, for the iterators. */
  pairs$(): readonly string[] {
    return this.#pairs;
  }

  /** Takes the parameters of a query. */
  read$(query: string): void {
    this.#pairs = formPairs(query.startsWith("?") ? query.slice(1) : query);
  }

  /** Tells `url` of each change. */
  belongTo$(url: URL): void {
    this.#url = url;
  }

  #tell(): void {
    this.#url?.query$(formText(this.#pairs));
  }

  #is(place: number, name: string, value: string | undefined): boolean {
    return elementAt(this.#pairs, place) === name &&
      (value === undefined || elementAt(this.#pairs, place + 1) === value);
  }

  #placeOf(name: string, value: string | undefined): number {
    const key = stringToWellFormed(name);
    const only = wellFormed(value);
    for (let place = 0; place < this.#pairs.length; place += 2) {
      if (this.#is(place, key, only)) {
        return place;
      }
    }
    return -1;
  }
}
