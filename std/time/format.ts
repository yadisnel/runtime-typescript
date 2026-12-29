// The patterns of `format` (028 FR-005): the letters of the contract, and texts between single quotes.

import { digits, offsetText } from "./calendar.ts";
import { badPattern } from "./errors.ts";
import { localeChecked, quotientOf, timeName } from "./native.ts";
import type { PlainDate, PlainTime } from "./plain.ts";

/** What a value has for the letters of a pattern. */
interface Parts {
  readonly date?: PlainDate;
  readonly time?: PlainTime;
  readonly offset?: i32;
  readonly zone?: string;
}

const ENGLISH = "en";
const QUOTE = "'";
const NANOS_PER_MILLI: i64 = 1_000_000;
/** The place of Monday among the names of `timeName`, after the months. */
const MONDAY: i32 = 12;

function isLetter(c: string): boolean {
  return (c >= "a" && c <= "z") || (c >= "A" && c <= "Z");
}

function yearDigits(year: i64): string {
  return year < 0 ? `-${digits(year, 4)}` : digits(year, 4);
}

function ofDate(field: string, date: PlainDate, tag: string): string | null {
  switch (field) {
    case "yyyy":
      return yearDigits(date.year);
    case "MM":
      return digits(date.month, 2);
    case "MMMM":
      return timeName(tag, date.month - 1);
    case "dd":
      return digits(date.day, 2);
    case "EEE":
      return timeName(tag, MONDAY + date.dayOfWeek - 1);
    default:
      return null;
  }
}

function ofTime(field: string, time: PlainTime): string | null {
  switch (field) {
    case "HH":
      return digits(time.hour, 2);
    case "mm":
      return digits(time.minute, 2);
    case "ss":
      return digits(time.second, 2);
    case "SSS":
      return digits(quotientOf<i64>(time.nanosecond, NANOS_PER_MILLI), 3);
    default:
      return null;
  }
}

/** The text of a field, the same letter some times. */
function fieldText(field: string, parts: Parts, tag: string): string {
  const { date, time, offset, zone } = parts;
  const ofParts =
    (date === undefined ? null : ofDate(field, date, tag)) ??
    (time === undefined ? null : ofTime(field, time));
  if (ofParts !== null) {
    return ofParts;
  }
  if (field === "XXX" && offset !== undefined) {
    return offsetText(offset, true);
  }
  if (field === "VV" && zone !== undefined) {
    return zone;
  }
  throw badPattern(`The pattern has \`${field}\`, which is no field of the value`);
}

/** The place after the last letter that is the one at `start`. */
function runEnd(pattern: string, start: number): number {
  let end = start + 1;
  while (end < pattern.length && pattern.charAt(end) === pattern.charAt(start)) {
    end += 1;
  }
  return end;
}

/** The text of a value by a pattern, with the names of a locale. */
export function formatted(pattern: string, parts: Parts, locale: string = ENGLISH): string {
  const tag = localeChecked(locale);
  let text = "";
  let at = 0;
  while (at < pattern.length) {
    const c = pattern.charAt(at);
    if (c === QUOTE) {
      const end = pattern.indexOf(QUOTE, at + 1);
      if (end < 0) {
        throw badPattern("A quote of the pattern has no pair");
      }
      // Two quotes together are one.
      text += end === at + 1 ? QUOTE : pattern.slice(at + 1, end);
      at = end + 1;
    } else if (isLetter(c)) {
      const end = runEnd(pattern, at);
      text += fieldText(pattern.slice(at, end), parts, tag);
      at = end;
    } else {
      text += c;
      at += 1;
    }
  }
  return text;
}
