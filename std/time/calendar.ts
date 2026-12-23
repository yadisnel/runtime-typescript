// The ISO 8601 calendar over days since the epoch, and the whole divisions of the module.

import { outOfRange } from "./errors.ts";
import { quotientOf, remainderOf, wrapped } from "./native.ts";

export const NANOS_PER_SECOND: i64 = 1_000_000_000;
export const SECONDS_PER_DAY: i64 = 86_400;
export const SECONDS_PER_HOUR: i64 = 3600;
export const SECONDS_PER_MINUTE: i64 = 60;
export const MONTHS_PER_YEAR: i64 = 12;
export const DAYS_PER_WEEK: i64 = 7;
/** The days that a `PlainDate` can be, as in Temporal: from -271821-04-19 to +275760-09-13. */
const FIRST_DAY: i64 = -100_000_001;
const LAST_DAY: i64 = 100_000_000;
/** The last year with one of those days. */
const LAST_YEAR: i64 = 275_760;
/** The days from 1 March of the year 0 to the epoch. */
const DAYS_TO_EPOCH: i64 = 719_468;
const DAYS_PER_ERA: i64 = 146_097;

/** The date of a day. */
export interface Civil {
  readonly year: i32;
  readonly month: i32;
  readonly day: i32;
}

/** The greatest whole number up to `a / b`, for a `b` above 0. */
export function floorDiv(a: i64, b: i64): i64 {
  const quotient = quotientOf<i64>(a, b);
  return remainderOf<i64>(a, b) < 0 ? quotient - 1 : quotient;
}

/** What `floorDiv` leaves, from 0 to `b`. */
export function floorMod(a: i64, b: i64): i64 {
  const rest = remainderOf<i64>(a, b);
  return rest < 0 ? rest + b : rest;
}

/** An integer that is known to fit. */
export function small(value: i64): i32 {
  return wrapped<i64, i32>(value);
}

export function isLeap(year: i64): boolean {
  return year % 4 === 0 && (year % 100 !== 0 || year % 400 === 0);
}

export function monthLength(year: i64, month: i64): i64 {
  if (month === 2) {
    return isLeap(year) ? 29 : 28;
  }
  return month === 4 || month === 6 || month === 9 || month === 11 ? 30 : 31;
}

/** The days from the epoch to a date that the calendar has. */
export function daysFrom(year: i64, month: i64, day: i64): i64 {
  // The years start in March, so a leap day is the last one.
  const isLate = month > 2;
  const start = isLate ? year : year - 1;
  const months = isLate ? month - 3 : month + 9;
  const leapDays = floorDiv(start, 4) - floorDiv(start, 100) + floorDiv(start, 400);
  const inYear = quotientOf<i64>(months * 153 + 2, 5) + day - 1;
  return start * 365 + leapDays + inYear - DAYS_TO_EPOCH;
}

export function civilOf(days: i64): Civil {
  const fromMarch = days + DAYS_TO_EPOCH;
  const era = floorDiv(fromMarch, DAYS_PER_ERA);
  const inEra = floorMod(fromMarch, DAYS_PER_ERA);
  const leapDays = quotientOf<i64>(inEra, 1460);
  const others = quotientOf<i64>(inEra, 36_524) - quotientOf<i64>(inEra, 146_096);
  const year = quotientOf<i64>(inEra - leapDays + others, 365);
  const inYear = inEra - (year * 365 + quotientOf<i64>(year, 4) - quotientOf<i64>(year, 100));
  const months = quotientOf<i64>(inYear * 5 + 2, 153);
  const day = inYear - quotientOf<i64>(months * 153 + 2, 5) + 1;
  const isNext = months >= 10;
  return {
    year: small(year + era * 400 + (isNext ? 1 : 0)),
    month: small(isNext ? months - 9 : months + 3),
    day: small(day),
  };
}

/** `days`, when a date can be that far from the epoch. */
export function checkedDays(days: i64): i64 {
  if (days < FIRST_DAY || days > LAST_DAY) {
    throw outOfRange("The date is out of the range from -271821-04-19 to +275760-09-13");
  }
  return days;
}

/** The days of a date, which may not be one of the calendar. */
export function daysOf(year: i64, month: i64, day: i64): i64 {
  const isMonth = month >= 1 && month <= MONTHS_PER_YEAR;
  if (!isMonth || day < 1 || day > monthLength(year, month)) {
    throw outOfRange(`The calendar has no day ${day} of the month ${month} of the year ${year}`);
  }
  // A year far away would overflow the count of its days.
  return checkedDays(
    year > LAST_YEAR || year < -LAST_YEAR ? LAST_DAY + 1 : daysFrom(year, month, day),
  );
}

export function order(a: i64, b: i64): -1 | 0 | 1 {
  if (a === b) {
    return 0;
  }
  return a < b ? -1 : 1;
}

/** A whole number with `length` digits at least, without its sign. */
export function digits(value: i64, length: i32): string {
  const text = `${value < 0 ? -value : value}`;
  return text.padStart(length, "0");
}

/** `2026`, or `+012026` and `-000001` for the years that do not have four digits. */
export function yearText(year: i64): string {
  if (year >= 0 && year <= 9999) {
    return digits(year, 4);
  }
  return `${year < 0 ? "-" : "+"}${digits(year, 6)}`;
}

/** The nanoseconds of a second as `.123`, and nothing for 0. */
export function fractionText(nanos: i64): string {
  if (nanos === 0) {
    return "";
  }
  const text = digits(nanos, 9);
  let end = text.length;
  while (text.charAt(end - 1) === "0") {
    end -= 1;
  }
  return `.${text.slice(0, end)}`;
}

/** `+01:00`, or `Z` for UTC when `hasZulu`. The seconds of an old offset are rounded, as in Temporal. */
export function offsetText(offset: i64, hasZulu: boolean): string {
  if (offset === 0 && hasZulu) {
    return "Z";
  }
  const minutes = offsetMinutes(offset);
  const size = minutes < 0 ? -minutes : minutes;
  const hours = quotientOf<i64>(size, 60);
  return `${minutes < 0 ? "-" : "+"}${digits(hours, 2)}:${digits(size - hours * 60, 2)}`;
}

/** The minutes nearest to an offset in seconds. */
export function offsetMinutes(offset: i64): i64 {
  const size = offset < 0 ? -offset : offset;
  const minutes = quotientOf<i64>(size + 30, 60);
  return offset < 0 ? -minutes : minutes;
}
