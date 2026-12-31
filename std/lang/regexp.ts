// `RegExp` (`contracts/language/api-regexp.md`). The runtime keeps the last patterns that each core compiled, so an object
// holds two texts and the place where the next search starts. The members of `String` that take a pattern are here too.

import { Iterator } from "./iterator.ts";
import {
  integer,
  jsonObject,
  matchList,
  regexEscape,
  regexMatches,
  regexNames,
  regexReplace,
  regexSource,
  regexSplit,
  regexTest,
  retyped,
  stringSlice,
} from "./native.ts";

/** The flags in the order that `flags` gives them. */
const FLAGS = "dgimsuvy";
/** What `regexTest` gives for a text with a match. */
const MATCHES = 2;
/** The place of a group that took no part in a match. */
const NOWHERE = -1;
/** How many numbers the place of a match or of a group takes: its two ends. */
const ENDS = 2;
/** Every match. */
const ALL = -1;

function inOrder(flags: string): string {
  let all = "";
  for (const flag of FLAGS) {
    all += flags.includes(flag) ? flag : "";
  }
  return all;
}

/** The text between the ends at the place `at` of `ends`; none for a group that took no part. */
function part(text: string, ends: readonly number[], at: number): string | undefined {
  const start = ends[at] ?? NOWHERE;
  return start < 0 ? undefined : stringSlice(text, start, ends[at + 1] ?? start);
}

/** The text that each name of a pattern has in a match. */
type Texts = NonNullable<RegExpExecArray["groups"]>;
/** The two ends of each of them. */
type Places = NonNullable<RegExpIndicesArray["groups"]>;

/** The properties of a match that its list lacks. The compiler reads them behind the list. */
export class MatchRecord {
  constructor(
    readonly index: number,
    readonly input: string,
    readonly groups: Texts | undefined,
    readonly indices: RegExpIndicesArray | undefined,
  ) {}
}

/** The same for the places of a match. */
export class IndicesRecord {
  constructor(readonly groups: Places | undefined) {}
}

/** The groups with a name, `found` having the whole match first. Several may share a name, and one of them takes part. */
export function named<T, G>(names: readonly string[], found: readonly (T | undefined)[]):
  | G
  | undefined {
  const keys: string[] = [];
  const held: unknown[] = [];
  for (let at = 0; at < names.length; at += 1) {
    const name = names[at] ?? "";
    if (name === "") {
      continue;
    }
    const known = keys.indexOf(name);
    if (known < 0) {
      keys.push(name);
      held.push(found[at + 1]);
    } else {
      held[known] ??= found[at + 1];
    }
  }
  if (keys.length === 0) {
    return undefined;
  }
  const made: unknown[] = [];
  jsonObject(keys, held, made);
  const groups = made[0];
  return typeof groups === "object" && groups !== null ? retyped<object, G>(groups) : undefined;
}

export class RegExp {
  // JavaScript has nothing to list in one, so the fields are private.
  /** The pattern as it was given, which `source` writes as a literal. */
  readonly #pattern: string;
  readonly #flags: string;
  /** Whether a search starts at `lastIndex`. */
  readonly #moves: boolean;
  #next = 0;

  constructor(pattern: string | RegExp, flags?: string) {
    const text = typeof pattern === "string" ? pattern : pattern.#pattern;
    const given = flags ?? (typeof pattern === "string" ? "" : pattern.#flags);
    // It throws the `SyntaxError` of a wrong pattern.
    regexNames(text, given);
    this.#pattern = text;
    this.#flags = given.length > 1 ? inOrder(given) : given;
    this.#moves = given.includes("g") || given.includes("y");
  }

  /** `RegExp(pattern, flags)` without `new`, which gives the same object when there is nothing to change in it. */
  static called(pattern: string | RegExp, flags?: string): RegExp {
    return typeof pattern === "string" || flags !== undefined
      ? new RegExp(pattern, flags)
      : pattern;
  }

  static escape(text: string): string {
    return regexEscape(text);
  }

  get source(): string {
    return regexSource(this.#pattern);
  }

  get flags(): string {
    return this.#flags;
  }

  get lastIndex(): number {
    return this.#next;
  }

  set lastIndex(place: number) {
    this.#next = place;
  }

  get hasIndices(): boolean {
    return this.#flags.includes("d");
  }

  get global(): boolean {
    return this.#flags.includes("g");
  }

  get ignoreCase(): boolean {
    return this.#flags.includes("i");
  }

  get multiline(): boolean {
    return this.#flags.includes("m");
  }

  get dotAll(): boolean {
    return this.#flags.includes("s");
  }

  get unicode(): boolean {
    return this.#flags.includes("u");
  }

  get unicodeSets(): boolean {
    return this.#flags.includes("v");
  }

  get sticky(): boolean {
    return this.#flags.includes("y");
  }

  toString(): string {
    return `/${this.source}/${this.flags}`;
  }

  test(text: string): boolean {
    return this.#moves
      ? this.next(text).length > 0
      : regexTest(this.#pattern, this.#flags, text) === MATCHES;
  }

  /** The ends of the next match and of its groups, none without one. With `g` or `y` the search starts at `lastIndex`. */
  next(text: string): readonly number[] {
    const from = this.#moves ? integer(this.#next) : 0;
    const ends = from > text.length ? [] : regexMatches(this.#pattern, this.#flags, text, from, 1);
    if (this.#moves) {
      this.#next = ends[1] ?? 0;
    }
    return ends;
  }

  exec(text: string): RegExpExecArray | null {
    const ends = this.next(text);
    return ends.length === 0
      ? null
      : this.found(text, ends, 0, regexNames(this.#pattern, this.#flags));
  }

  /** The match whose ends are at the place `at` of `ends`, with those of its groups after them. */
  found(
    text: string,
    ends: readonly number[],
    at: number,
    names: readonly string[],
  ): RegExpExecArray {
    const parts: (string | undefined)[] = [];
    for (let group = 0; group <= names.length; group += 1) {
      parts.push(part(text, ends, at + group * ENDS));
    }
    const places = this.hasIndices ? placesOf(ends, at, names) : undefined;
    const record = new MatchRecord(ends[at] ?? 0, text, named<string, Texts>(names, parts), places);
    return matchList<RegExpExecArray>(parts, record);
  }

  /** `String.prototype.match`. */
  matched(text: string): RegExpMatchArray | null {
    if (!this.global) {
      return this.exec(text);
    }
    this.#next = 0;
    const ends = regexMatches(this.#pattern, this.#flags, text, 0, ALL);
    const step = (regexNames(this.#pattern, this.#flags).length + 1) * ENDS;
    const all: (string | undefined)[] = [];
    for (let at = 0; at < ends.length; at += step) {
      all.push(part(text, ends, at));
    }
    return all.length === 0 ? null : retyped<(string | undefined)[], RegExpMatchArray>(all);
  }

  /** `String.prototype.matchAll`. */
  allMatches(text: string): Iterator<RegExpExecArray> {
    const from = integer(this.#next);
    const ends = from > text.length
      ? []
      : regexMatches(this.#pattern, this.#flags, text, from, ALL);
    return new Matches(this, text, ends, regexNames(this.#pattern, this.#flags));
  }

  /** `String.prototype.replace` with a text. */
  replaced(text: string, by: string): string {
    if (this.global) {
      this.#next = 0;
      return regexReplace(this.#pattern, this.#flags, text, by, 0, true);
    }
    const start = this.#moves ? this.next(text)[0] : 0;
    return start === undefined
      ? text
      : regexReplace(this.#pattern, this.#flags, text, by, start, false);
  }

  /** `String.prototype.replace` with what `by` gives for each match. */
  replacedBy(text: string, by: (match: string, ...rest: unknown[]) => string): string {
    const isGlobal = this.global;
    if (isGlobal) {
      this.#next = 0;
    }
    const ends = isGlobal
      ? regexMatches(this.#pattern, this.#flags, text, 0, ALL)
      : this.next(text);
    const names = regexNames(this.#pattern, this.#flags);
    const hasNames = names.some((name) => name !== "");
    const step = (names.length + 1) * ENDS;
    let out = "";
    let copied = 0;
    for (let at = 0; at < ends.length; at += step) {
      const start = ends[at] ?? 0;
      const match = part(text, ends, at) ?? "";
      const parts: (string | undefined)[] = [match];
      for (let group = at + ENDS; group < at + step; group += ENDS) {
        parts.push(part(text, ends, group));
      }
      const rest: unknown[] = [...parts.slice(1), start, text];
      const groups = hasNames ? named<string, Texts>(names, parts) : undefined;
      if (groups !== undefined) {
        rest.push(groups);
      }
      out += stringSlice(text, copied, start) + by(match, ...rest);
      copied = ends[at + 1] ?? copied;
    }
    return out + stringSlice(text, copied, text.length);
  }

  /** `String.prototype.search`. */
  place(text: string): number {
    return regexMatches(this.#pattern, this.#flags, text, 0, 1)[0] ?? NOWHERE;
  }

  /** `String.prototype.split`. */
  pieces(text: string, limit: number): string[] {
    const ends = regexSplit(this.#pattern, this.#flags, text, limit);
    const all: string[] = [];
    for (let at = 0; at < ends.length; at += ENDS) {
      all.push(part(text, ends, at) ?? "");
    }
    return all;
  }

  [Symbol.match](text: string): RegExpMatchArray | null {
    return this.matched(text);
  }

  [Symbol.matchAll](text: string): Iterator<RegExpExecArray> {
    return this.allMatches(text);
  }

  [Symbol.replace](
    text: string,
    by: string | ((match: string, ...rest: unknown[]) => string),
  ): string {
    return typeof by === "string" ? this.replaced(text, by) : this.replacedBy(text, by);
  }

  [Symbol.search](text: string): number {
    return this.place(text);
  }

  [Symbol.split](text: string, limit?: number): string[] {
    return this.pieces(text, limit === undefined ? ALL : limit >>> 0);
  }
}

/** The ends of a match and of its groups, as `indices` has them. */
function placesOf(
  ends: readonly number[],
  at: number,
  names: readonly string[],
): RegExpIndicesArray {
  const places: ([number, number] | undefined)[] = [];
  for (let group = 0; group <= names.length; group += 1) {
    const start = ends[at + group * ENDS] ?? NOWHERE;
    places.push(start < 0 ? undefined : [start, ends[at + group * ENDS + 1] ?? start]);
  }
  const record = new IndicesRecord(named<[number, number], Places>(names, places));
  return matchList<RegExpIndicesArray>(places, record);
}

/** The matches of a pattern in a text. */
class Matches extends Iterator<RegExpExecArray> {
  #at = 0;
  readonly #pattern: RegExp;
  readonly #text: string;
  readonly #ends: readonly number[];
  readonly #names: readonly string[];

  constructor(pattern: RegExp, text: string, ends: readonly number[], names: readonly string[]) {
    super();
    this.#pattern = pattern;
    this.#text = text;
    this.#ends = ends;
    this.#names = names;
  }

  override get [Symbol.toStringTag](): string {
    return "RegExp String Iterator";
  }

  override next(): IteratorResult<RegExpExecArray, undefined> {
    const at = this.#at;
    if (at >= this.#ends.length) {
      return { done: true, value: undefined };
    }
    this.#at = at + (this.#names.length + 1) * ENDS;
    return { done: false, value: this.#pattern.found(this.#text, this.#ends, at, this.#names) };
  }
}
