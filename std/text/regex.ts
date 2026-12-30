// The regular expressions of `rt:text` (025 FR-003). The runtime finds the matches, and gives the two ends of each one
// and of its groups, -1 for a group that took no part.

import { Items } from "./items.ts";
import {
  fieldsOf,
  numberOf,
  recordOf,
  regexMatches,
  regexNames,
  regexReplace,
  regexSplit,
  regexTest,
  wholeOf,
} from "./native.ts";

const ALL: i64 = -1;
/** The place where a text starts. */
const START: i64 = 0;
/** What `regexTest` gives for a text with a match. */
const MATCHES = 2;
/** How many numbers the place of a match or of a group takes: its two ends. */
const ENDS = 2;
const FLAGS = "dgimsuvy";

/** Where a pattern is in a text, with its groups. */
export interface RegexMatch<Groups> {
  readonly text: string;
  /** The UTF-16 unit of the text where the match starts. */
  readonly index: i64;
  readonly groups: Groups;
}

/** The text at the place `at` of `ends`; none for a group that took no part. */
function cut(s: string, ends: readonly number[], at: number): string | undefined {
  const start = ends[at] ?? -1;
  return start < 0 ? undefined : s.slice(start, ends[at + 1]);
}

/**
 * A pattern with the flags of ECMAScript. `g` changes nothing: the method says how many matches it takes.
 * @example
 * ```ts
 * const word = Regex.compile("[a-z]+", "i");
 * console.log(word.test("Ada")); // true
 * console.log(word.replaceAll("a b", "x")); // x x
 * ```
 */
export class Regex<Groups> {
  /** For each property of `Groups`, where the ends of the groups with its name are, from those of the match. */
  private readonly places: readonly number[][];
  /** How many numbers a match takes. */
  private readonly width: number;

  private constructor(readonly source: string, readonly flags: string) {
    const names = regexNames(source, flags);
    this.width = (names.length + 1) * ENDS;
    this.places = fieldsOf<Groups>().map((field) => {
      const places: number[] = [];
      names.forEach((name, group) => {
        if (name === field) {
          places.push((group + 1) * ENDS);
        }
      });
      return places;
    });
  }

  /** The pattern of a text that is known when the program runs. */
  static compile(pattern: string, flags: string = ""): Regex<Record<never, never>> {
    return new Regex<Record<never, never>>(pattern, flags);
  }

  /** The pattern of a template of `re`. */
  private static tagged<Groups>(template: string): Regex<Groups> {
    const slash = template.lastIndexOf("/");
    const flags = template.slice(slash + 1);
    const hasFlags = slash >= 0 && flags.split("").every((flag) => FLAGS.includes(flag));
    return hasFlags
      ? new Regex<Groups>(template.slice(0, slash), flags)
      : new Regex<Groups>(template, "");
  }

  test(s: string): boolean {
    return regexTest(this.source, this.flags, s) === MATCHES;
  }

  /** The first match from the UTF-16 unit `from` on. */
  find(s: string, from: i64 = 0): RegexMatch<Groups> | null {
    const ends = regexMatches(this.source, this.flags, s, from, 1);
    return ends.length === 0 ? null : this.matchAt(s, ends, 0);
  }

  findAll(s: string): IteratorObject<RegexMatch<Groups>> {
    return new Items(this.matches(s, ALL));
  }

  /** The groups of the first match. */
  captures(s: string): Groups | null {
    const found = this.find(s);
    return found === null ? null : found.groups;
  }

  /** `s` with `by` in place of its first match. A text may have `$1`, `$<name>` and `$&`, as in JavaScript. */
  replace(s: string, by: string | ((m: RegexMatch<Groups>) => string)): string {
    return typeof by === "string"
      ? regexReplace(this.source, this.flags, s, by, START, false)
      : this.replaced(s, by, 1);
  }

  /** The same for every match. */
  replaceAll(s: string, by: string | ((m: RegexMatch<Groups>) => string)): string {
    return typeof by === "string"
      ? regexReplace(this.source, this.flags, s, by, START, true)
      : this.replaced(s, by, ALL);
  }

  /** The texts between the matches, and after each one the groups of its match: an empty text for one without part. */
  split(s: string, limit: i64 = ALL): string[] {
    const ends = regexSplit(this.source, this.flags, s, limit);
    const pieces: string[] = [];
    for (let at = 0; at < ends.length; at += ENDS) {
      pieces.push(cut(s, ends, at) ?? "");
    }
    return pieces;
  }

  private matches(s: string, most: i64): RegexMatch<Groups>[] {
    const ends = regexMatches(this.source, this.flags, s, 0, most);
    const found: RegexMatch<Groups>[] = [];
    for (let at = 0; at < ends.length; at += this.width) {
      found.push(this.matchAt(s, ends, at));
    }
    return found;
  }

  /** The match whose ends start at the place `at`. */
  private matchAt(s: string, ends: readonly number[], at: number): RegexMatch<Groups> {
    const groups = this.places.map((places) => {
      // Of the groups with one name, at most one takes part.
      const place = places.find((place) => (ends[at + place] ?? -1) >= 0);
      return place === undefined ? undefined : cut(s, ends, at + place);
    });
    return {
      text: cut(s, ends, at) ?? "",
      index: wholeOf(ends[at] ?? 0),
      groups: recordOf<Groups>(groups),
    };
  }

  private replaced(s: string, by: (m: RegexMatch<Groups>) => string, most: i64): string {
    const parts: string[] = [];
    let done = 0;
    for (const found of this.matches(s, most)) {
      const start = numberOf(found.index);
      parts.push(s.slice(done, start), by(found));
      done = start + found.text.length;
    }
    parts.push(s.slice(done));
    return parts.join("");
  }
}

/**
 * The pattern written in the template, with its flags after a last `/`: ``re`\d+/i` ``.
 * @example
 * ```ts
 * const date = re<{ year: string }>`(?<year>\d{4})-\d{2}`;
 * console.log(date.captures("2026-03")?.year); // 2026
 * ```
 */
export function re<Groups>(strings: TemplateStringsArray, ..._subs: never[]): Regex<Groups> {
  return Regex["tagged"]<Groups>(strings.raw[0] ?? "");
}
