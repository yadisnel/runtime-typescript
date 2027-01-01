// The members of `String` (`contracts/language/api-string.md`) over the functions of the runtime, which work on the bytes of
// 004. The rules for the names are those of `array.ts`; a name that ends in `$f` is the member called with a function
// as its last argument.
//
// An index becomes a whole number when the runtime takes it, 0 for a NaN.

import { comparedTexts } from "./intl.ts";
import { placesOf, type Sized } from "./iterator.ts";
import {
  integer,
  isList,
  localeChecked,
  retyped,
  stringCharAt,
  stringCharCodeAt,
  stringCodePointAt,
  stringEndsWith,
  stringFromCodePoint,
  stringIndexOf,
  stringIsWellFormed,
  stringLastIndexOf,
  stringLength,
  stringNormalize,
  stringPad,
  stringRepeat,
  stringReplace,
  stringSlice,
  stringSplit,
  stringStartsWith,
  stringSubstring,
  stringToLocaleCase,
  stringToLowerCase,
  stringToUpperCase,
  stringToWellFormed,
  stringTrim,
  textOf,
} from "./native.ts";

/** Past the end of every string. */
const END = 9007199254740991;
/** The sides `stringTrim` takes the white space from. */
const START_SIDE = 1;
const END_SIDE = 2;
const BOTH_SIDES = 3;

export function fromCharCode(...codes: number[]): string {
  let text = "";
  for (const code of codes) {
    text += stringFromCodePoint(code & 0xffff);
  }
  return text;
}

export function fromCodePoint(...points: number[]): string {
  let text = "";
  for (const point of points) {
    // A number with decimals is no code point, and neither is -1.
    text += stringFromCodePoint(integer(point) === point ? point : -1);
  }
  return text;
}

/** What a call that is not of a template gives: the texts of `template.raw` with one of `parts` after each but the last. */
export function raw(
  template: { readonly raw: readonly string[] | Sized },
  ...parts: unknown[]
): string {
  const given = template.raw;
  const texts = typeof given === "string"
    ? split(given, "")
    : isList(given)
    ? retyped<readonly string[] | Sized, readonly string[]>(given)
    : placesOf<string>(given);
  let text = "";
  for (let place = 0; place < texts.length; place += 1) {
    text += textOf(texts[place]);
    if (place < parts.length && place < texts.length - 1) {
      text += textOf(parts[place]);
    }
  }
  return text;
}

export function at(self: string, place: number): string | undefined {
  const length = stringLength(self);
  const whole = integer(place);
  const position = whole < 0 ? length + whole : whole;
  return position < 0 || position >= length ? undefined : stringCharAt(self, position);
}

export function charAt(self: string, place: number): string {
  return stringCharAt(self, place);
}

export function charCodeAt(self: string, place: number): number {
  return stringCharCodeAt(self, place);
}

export function codePointAt(self: string, place: number): number | undefined {
  const point = stringCodePointAt(self, place);
  return point < 0 ? undefined : point;
}

export function concat(self: string, ...strings: string[]): string {
  let text = self;
  for (const next of strings) {
    text += next;
  }
  return text;
}

export function endsWith(self: string, search: string, end?: number): boolean {
  return stringEndsWith(self, search, end === undefined ? END : end);
}

export function includes(self: string, search: string, from?: number): boolean {
  return stringIndexOf(self, search, from === undefined ? 0 : from) >= 0;
}

export function indexOf(self: string, search: string, from?: number): number {
  return stringIndexOf(self, search, from === undefined ? 0 : from);
}

export function isWellFormed(self: string): boolean {
  return stringIsWellFormed(self);
}

export function lastIndexOf(self: string, search: string, from?: number): number {
  // A NaN is the end here, and not 0.
  return stringLastIndexOf(self, search, from === undefined || from !== from ? END : from);
}

export function normalize(self: string, form?: string): string {
  return stringNormalize(self, form === undefined ? "NFC" : form);
}

export function padEnd(self: string, length: number, fill?: string): string {
  return stringPad(self, length, fill === undefined ? " " : fill, true);
}

export function padStart(self: string, length: number, fill?: string): string {
  return stringPad(self, length, fill === undefined ? " " : fill, false);
}

export function repeat(self: string, times: number): string {
  return stringRepeat(self, times);
}

export function replace(self: string, search: string, replacement: string): string {
  return stringReplace(self, search, replacement, false);
}

export function replace$f(
  self: string,
  search: string,
  replacer: (match: string, offset: number, whole: string) => string,
): string {
  const found = stringIndexOf(self, search, 0);
  if (found < 0) {
    return self;
  }
  const end = found + stringLength(search);
  return stringSlice(self, 0, found) + replacer(search, found, self) + stringSlice(self, end, END);
}

export function replaceAll(self: string, search: string, replacement: string): string {
  return stringReplace(self, search, replacement, true);
}

export function replaceAll$f(
  self: string,
  search: string,
  replacer: (match: string, offset: number, whole: string) => string,
): string {
  const length = stringLength(search);
  // An empty string is found before each unit and at the end.
  const step = length > 0 ? length : 1;
  const last = stringLength(self);
  let text = "";
  let copied = 0;
  let found = stringIndexOf(self, search, 0);
  while (found >= 0) {
    text += stringSlice(self, copied, found) + replacer(search, found, self);
    copied = found + length;
    found = found + step > last ? -1 : stringIndexOf(self, search, found + step);
  }
  return text + stringSlice(self, copied, END);
}

export function slice(self: string, start?: number, end?: number): string {
  return stringSlice(self, start === undefined ? 0 : start, end === undefined ? END : end);
}

export function split(self: string, separator: string, limit?: number): string[] {
  return stringSplit(self, separator, limit === undefined ? -1 : limit >>> 0);
}

export function startsWith(self: string, search: string, position?: number): boolean {
  return stringStartsWith(self, search, position === undefined ? 0 : position);
}

export function substring(self: string, start: number, end?: number): string {
  return stringSubstring(self, start, end === undefined ? END : end);
}

/** The first of `locales`, which are all tags of a locale; an empty text when there is none. */
function preferred(locales?: string | string[]): string {
  if (locales === undefined) {
    return "";
  }
  if (typeof locales === "string") {
    return localeChecked(locales);
  }
  let first: string | undefined;
  for (const locale of locales) {
    const tag = localeChecked(locale);
    first ??= tag;
  }
  return first ?? "";
}

export function localeCompare(
  self: string,
  that: string,
  locales?: Intl.LocalesArgument,
  options?: Intl.CollatorOptions,
): number {
  return comparedTexts(self, that, locales, options);
}

export function toLocaleLowerCase(self: string, locales?: string | string[]): string {
  return stringToLocaleCase(self, preferred(locales), false);
}

export function toLocaleUpperCase(self: string, locales?: string | string[]): string {
  return stringToLocaleCase(self, preferred(locales), true);
}

export function toLowerCase(self: string): string {
  return stringToLowerCase(self);
}

export function toString(self: string): string {
  return self;
}

export function toUpperCase(self: string): string {
  return stringToUpperCase(self);
}

export function toWellFormed(self: string): string {
  return stringToWellFormed(self);
}

export function trim(self: string): string {
  return stringTrim(self, BOTH_SIDES);
}

export function trimEnd(self: string): string {
  return stringTrim(self, END_SIDE);
}

export function trimStart(self: string): string {
  return stringTrim(self, START_SIDE);
}

export function valueOf(self: string): string {
  return self;
}

export function toLocaleString(self: string): string {
  return self;
}
