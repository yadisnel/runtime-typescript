import { MARK, NOTHING } from "./classes.ts";
import { Items } from "./items.ts";
import {
  localeChecked,
  pointOf,
  textClass,
  textFold,
  textSegments,
  textWidth,
  wholeOf,
} from "./native.ts";

/** The granularities of `textSegments`. */
export const GRAPHEMES = 0;
export const WORDS = 1;

type Form = "NFC" | "NFD" | "NFKC" | "NFKD";

/**
 * The extended grapheme clusters of `s` (UAX #29): what a person reads as one character.
 * @example
 * ```ts
 * console.log([...graphemes("añ😀")].join("|")); // a|ñ|😀
 * ```
 */
export function graphemes(s: string): IteratorObject<string> {
  return new Items(textSegments(s, GRAPHEMES));
}

/**
 * How many characters a person sees in a text; an emoji is one.
 * @example
 * ```ts
 * console.log(graphemeCount("👨‍👩‍👧é")); // 2
 * ```
 */
export function graphemeCount(s: string): i64 {
  return wholeOf(textSegments(s, GRAPHEMES).length);
}

/**
 * The code points of a text, one by one.
 * @example
 * ```ts
 * console.log([...codePoints("a😀")].length); // 2
 * ```
 */
export function codePoints(s: string): IteratorObject<i32> {
  const points: i32[] = [];
  for (const c of s) {
    points.push(pointOf(c.codePointAt(0) ?? 0));
  }
  return new Items(points);
}

/** Whether a segment is a word: it has a letter or a number. A mark alone, or over a sign, is none. */
function isWord(segment: string): boolean {
  for (const c of segment) {
    const found = textClass(c.codePointAt(0) ?? 0);
    if (found !== NOTHING && found !== MARK) {
      return true;
    }
  }
  return false;
}

/**
 * The words of `s` (UAX #29), without the spaces and the punctuation between them. The rules are those of any locale.
 * @example
 * ```ts
 * console.log([...words("Hello, world!")].join("|")); // Hello|world
 * ```
 */
export function words(s: string, locale?: string): IteratorObject<string> {
  if (locale !== undefined) {
    localeChecked(locale);
  }
  return new Items(textSegments(s, WORDS).filter(isWord));
}

/**
 * The cells of a terminal that `s` takes (UAX #11). An emoji takes two.
 * @example
 * ```ts
 * console.log(displayWidth("a😀")); // 3
 * ```
 */
export function displayWidth(s: string): i64 {
  return wholeOf(textWidth(s));
}

/**
 * The text in a normal form of Unicode, so that equal texts have equal code points.
 * @example
 * ```ts
 * console.log(normalize("e\u0301", "NFC").length); // 1
 * ```
 */
export function normalize(s: string, form: Form): string {
  return s.normalize(form);
}

/**
 * Whether a text is already in a normal form of Unicode.
 * @example
 * ```ts
 * console.log(isNormalized("e\u0301", "NFC")); // false
 * ```
 */
export function isNormalized(s: string, form: Form): boolean {
  return s.normalize(form) === s;
}

/**
 * The full case folding of `s`, to compare texts without case.
 * @example
 * ```ts
 * console.log(caseFold("Straße") === caseFold("STRASSE")); // true
 * ```
 */
export function caseFold(s: string): string {
  return textFold(s);
}

/**
 * Whether two texts are the same but for their capitals.
 * @example
 * ```ts
 * console.log(equalsIgnoreCase("Content-Type", "content-type")); // true
 * ```
 */
export function equalsIgnoreCase(a: string, b: string): boolean {
  return a === b || textFold(a) === textFold(b);
}
