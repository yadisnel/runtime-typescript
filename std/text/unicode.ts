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

/** The extended grapheme clusters of `s` (UAX #29): what a person reads as one character. */
export function graphemes(s: string): IteratorObject<string> {
  return new Items(textSegments(s, GRAPHEMES));
}

export function graphemeCount(s: string): i64 {
  return wholeOf(textSegments(s, GRAPHEMES).length);
}

export function codePoints(s: string): IteratorObject<i32> {
  const points: i32[] = [];
  for (const c of s) {
    points.push(pointOf(c.codePointAt(0) ?? 0));
  }
  return new Items(points);
}

/** Whether a segment is a word: it has a letter or a number. */
function isWord(segment: string): boolean {
  for (const c of segment) {
    if (textClass(c.codePointAt(0) ?? 0) !== 0) {
      return true;
    }
  }
  return false;
}

/** The words of `s` (UAX #29), without the spaces and the punctuation between them. The rules are those of any locale. */
export function words(s: string, locale?: string): IteratorObject<string> {
  if (locale !== undefined) {
    localeChecked(locale);
  }
  return new Items(textSegments(s, WORDS).filter(isWord));
}

/** The cells of a terminal that `s` takes (UAX #11). An emoji takes two. */
export function displayWidth(s: string): i64 {
  return wholeOf(textWidth(s));
}

export function normalize(s: string, form: Form): string {
  return s.normalize(form);
}

export function isNormalized(s: string, form: Form): boolean {
  return s.normalize(form) === s;
}

/** The full case folding of `s`, to compare texts without case. */
export function caseFold(s: string): string {
  return textFold(s);
}

export function equalsIgnoreCase(a: string, b: string): boolean {
  return a === b || textFold(a) === textFold(b);
}
