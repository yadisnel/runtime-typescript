// `PlainDate`, `PlainTime` and `PlainDateTime` (028): a date and a time of day without a place, with the arithmetic of
// Temporal for the ISO 8601 calendar.

import { readAsText } from "../json/classes.ts";
import {
  type Civil,
  checkedDays,
  civilOf,
  DAYS_PER_WEEK,
  daysFrom,
  daysOf,
  digits,
  floorDiv,
  floorMod,
  fractionText,
  isLeap,
  MONTHS_PER_YEAR,
  monthLength,
  NANOS_PER_SECOND,
  order,
  SECONDS_PER_DAY,
  SECONDS_PER_HOUR,
  SECONDS_PER_MINUTE,
  small,
  yearText,
} from "./calendar.ts";
import { clock } from "./clock.ts";
import type { Duration } from "./duration.ts";
import { notA, outOfRange } from "./errors.ts";
import { formatted } from "./format.ts";
import { quotientOf } from "./native.ts";
import { Reader, type TimeFields, timeFields } from "./read.ts";
import { type Disambiguation, TimeZone, zoneOf } from "./zone.ts";
import { type ZonedDateTime, zonedAt, zonedFrom } from "./zoned.ts";

/** The time between two dates. The parts have the sign of the whole, and those over the unit asked are 0. */
export interface DatePeriod {
  readonly years: i32;
  readonly months: i32;
  readonly weeks: i32;
  readonly days: i32;
}

/** What is added to a date. */
interface DateAmount {
  readonly years?: i32;
  readonly months?: i32;
  readonly weeks?: i32;
  readonly days?: i32;
}

/** What is added to a date with its time. */
interface DateTimeAmount {
  readonly years?: i32;
  readonly months?: i32;
  readonly days?: i32;
  readonly hours?: i32;
  readonly minutes?: i32;
  readonly seconds?: i32;
}

type DateUnit = "days" | "weeks" | "months" | "years";

export function dateText(date: Civil): string {
  return `${yearText(date.year)}-${digits(date.month, 2)}-${digits(date.day, 2)}`;
}

/** `10:30:00`, without the fraction. */
export function clockText(time: TimeFields): string {
  return `${digits(time.hour, 2)}:${digits(time.minute, 2)}:${digits(time.second, 2)}`;
}

/** The date of a day, which has to be in the range. */
export function dateOf(days: i64): PlainDate {
  const civil = civilOf(checkedDays(days));
  return new PlainDate(civil.year, civil.month, civil.day);
}

/** The days from the epoch to a date. */
export function epochDays(date: PlainDate): i64 {
  return daysFrom(date.year, date.month, date.day);
}

/** The seconds of the day that a time is. */
export function secondOf(time: PlainTime): i64 {
  const hours: i64 = time.hour;
  const minutes: i64 = time.minute;
  return hours * SECONDS_PER_HOUR + minutes * SECONDS_PER_MINUTE + time.second;
}

/** The time of day at a second of it. */
export function timeAt(second: i64, nanos: i64): PlainTime {
  const fields = timeFields(second, nanos);
  return new PlainTime(fields.hour, fields.minute, fields.second, fields.nanosecond);
}

/** The first `day` of a month that is counted from the year 0, or the last day of a month without it. */
function inMonth(months: i64, day: i64, overflow: "constrain" | "reject"): i64 {
  const year = floorDiv(months, MONTHS_PER_YEAR);
  const month = floorMod(months, MONTHS_PER_YEAR) + 1;
  const last = monthLength(year, month);
  if (day > last && overflow === "constrain") {
    return daysOf(year, month, last);
  }
  return daysOf(year, month, day);
}

/** The months of a date from the year 0. */
function monthsOf(year: i64, month: i64): i64 {
  return year * MONTHS_PER_YEAR + month - 1;
}

/** `date` some months and then some days later. */
export function movedDate(
  date: PlainDate,
  months: i64,
  days: i64,
  overflow: "constrain" | "reject",
): PlainDate {
  const start = inMonth(monthsOf(date.year, date.month) + months, date.day, overflow);
  return dateOf(start + days);
}

/** The months of an amount. */
export function monthsIn(p: { readonly years?: i32; readonly months?: i32 }): i64 {
  const years: i64 = p.years ?? 0;
  return years * MONTHS_PER_YEAR + (p.months ?? 0);
}

function daysIn(p: DateAmount): i64 {
  const weeks: i64 = p.weeks ?? 0;
  return weeks * DAYS_PER_WEEK + (p.days ?? 0);
}

/** The whole months from a date to another, as Temporal counts them: the day of the first is kept. */
function monthsUntil(from: PlainDate, to: PlainDate): i64 {
  const months = monthsOf(to.year, to.month) - monthsOf(from.year, from.month);
  if (months > 0 && from.day > to.day) {
    return months - 1;
  }
  return months < 0 && from.day < to.day ? months + 1 : months;
}

/** The week of ISO 8601: the first one has the first Thursday of the year. */
function isoWeek(date: PlainDate): i64 {
  // The Thursday of the week says the year that the week is of.
  const thursday = epochDays(date) - date.dayOfWeek + 4;
  const year = civilOf(thursday).year;
  return quotientOf<i64>(thursday - daysFrom(year, 1, 1), DAYS_PER_WEEK) + 1;
}

/**
 * A day of the calendar, without a time or a zone.
 * @example
 * ```ts
 * const invoice = PlainDate.parse("2026-01-31");
 * console.log(invoice.add({ months: 1 }).toString()); // 2026-02-28
 * console.log(invoice.daysInMonth); // 31
 * ```
 */
export class PlainDate {
  readonly year: i32;
  readonly month: i32;
  readonly day: i32;

  constructor(year: i32, month: i32, day: i32) {
    daysOf(year, month, day);
    this.year = year;
    this.month = month;
    this.day = day;
  }

  static parse(s: string): PlainDate {
    const reader = new Reader(s);
    const date = reader.date();
    if (date === null || !reader.isAtEnd()) {
      throw notA("a date as in ISO 8601", s);
    }
    return dateOf(daysOf(date.year, date.month, date.day));
  }

  static today(zone?: TimeZone | string): PlainDate {
    const place = zone === undefined ? TimeZone.system() : zoneOf(zone);
    return zonedAt(place, clock.now()).dateTime.date;
  }

  get dayOfWeek(): i32 {
    // The epoch was a Thursday.
    return small(floorMod(epochDays(this) + 3, DAYS_PER_WEEK) + 1);
  }

  get dayOfYear(): i32 {
    return small(epochDays(this) - daysFrom(this.year, 1, 1) + 1);
  }

  get weekOfYear(): i32 {
    return small(isoWeek(this));
  }

  get daysInMonth(): i32 {
    return small(monthLength(this.year, this.month));
  }

  get inLeapYear(): boolean {
    return isLeap(this.year);
  }

  add(
    p: { years?: i32; months?: i32; weeks?: i32; days?: i32 },
    overflow: "constrain" | "reject" = "constrain",
  ): PlainDate {
    return movedDate(this, monthsIn(p), daysIn(p), overflow);
  }

  subtract(p: { years?: i32; months?: i32; weeks?: i32; days?: i32 }): PlainDate {
    return movedDate(this, -monthsIn(p), -daysIn(p), "constrain");
  }

  until(o: PlainDate, unit: DateUnit = "days"): DatePeriod {
    const isByMonth = unit === "months" || unit === "years";
    const months = isByMonth ? monthsUntil(this, o) : 0;
    const start = inMonth(monthsOf(this.year, this.month) + months, this.day, "constrain");
    const days = epochDays(o) - start;
    const weeks = unit === "weeks" ? quotientOf<i64>(days, DAYS_PER_WEEK) : 0;
    const years = unit === "years" ? quotientOf<i64>(months, MONTHS_PER_YEAR) : 0;
    return {
      years: small(years),
      months: small(months - years * MONTHS_PER_YEAR),
      weeks: small(weeks),
      days: small(days - weeks * DAYS_PER_WEEK),
    };
  }

  with(p: { year?: i32; month?: i32; day?: i32 }): PlainDate {
    const year: i64 = p.year ?? this.year;
    const month: i64 = p.month ?? this.month;
    const day: i64 = p.day ?? this.day;
    if (month < 1 || month > MONTHS_PER_YEAR || day < 1) {
      throw outOfRange(`The calendar has no day ${day} of the month ${month}`);
    }
    return dateOf(inMonth(monthsOf(year, month), day, "constrain"));
  }

  compare(o: PlainDate): -1 | 0 | 1 {
    return order(epochDays(this), epochDays(o));
  }

  equals(o: PlainDate): boolean {
    return this.year === o.year && this.month === o.month && this.day === o.day;
  }

  toPlainDateTime(t?: PlainTime): PlainDateTime {
    return new PlainDateTime(this, t);
  }

  toZoned(zone: TimeZone | string, t?: PlainTime): ZonedDateTime {
    const start = new PlainDateTime(this, t).toZoned(zone);
    return t === undefined ? start.startOfDay() : start;
  }

  toString(): string {
    return dateText(this);
  }

  toJSON(): string {
    return dateText(this);
  }

  format(pattern: string, locale?: string): string {
    return formatted(pattern, { date: this }, locale);
  }
}

/** Checks a field of a time, from 0 to `last`. */
function checkField(name: string, value: i32, last: i32): void {
  if (value < 0 || value > last) {
    throw outOfRange(`The ${name} ${value} is not one from 0 to ${last}`);
  }
}

/**
 * A time of the day, without a day or a zone.
 * @example
 * ```ts
 * const opening = PlainTime.parse("09:30:00");
 * console.log(opening.add(Duration.minutes(45)).minute); // 15
 * ```
 */
export class PlainTime {
  readonly hour: i32;
  readonly minute: i32;
  readonly second: i32;
  readonly nanosecond: i32;

  constructor(hour: i32 = 0, minute: i32 = 0, second: i32 = 0, nanosecond: i32 = 0) {
    checkField("hour", hour, 23);
    checkField("minute", minute, 59);
    checkField("second", second, 59);
    checkField("nanosecond", nanosecond, 999_999_999);
    this.hour = hour;
    this.minute = minute;
    this.second = second;
    this.nanosecond = nanosecond;
  }

  static parse(s: string): PlainTime {
    const reader = new Reader(s);
    const time = reader.time();
    if (time === null || !reader.isAtEnd()) {
      throw notA("a time as in ISO 8601", s);
    }
    return timeAt(time.second, time.nanos);
  }

  add(d: Duration): PlainTime {
    const nanos = this.nanosecond + floorMod(d.totalNanos, NANOS_PER_SECOND);
    const carried = floorDiv(d.totalNanos, NANOS_PER_SECOND) + floorDiv(nanos, NANOS_PER_SECOND);
    const second = floorMod(secondOf(this) + carried, SECONDS_PER_DAY);
    return timeAt(second, floorMod(nanos, NANOS_PER_SECOND));
  }

  compare(o: PlainTime): -1 | 0 | 1 {
    const seconds = order(secondOf(this), secondOf(o));
    return seconds === 0 ? order(this.nanosecond, o.nanosecond) : seconds;
  }

  toString(): string {
    return clockText(this) + fractionText(this.nanosecond);
  }

  toJSON(): string {
    return this.toString();
  }

  format(pattern: string, locale?: string): string {
    return formatted(pattern, { time: this }, locale);
  }
}

/**
 * A day and a time, without a zone.
 * @example
 * ```ts
 * const meeting = PlainDateTime.parse("2026-03-10T09:30:00");
 * console.log(meeting.add({ hours: 2 }).time.hour); // 11
 * ```
 */
export class PlainDateTime {
  readonly date: PlainDate;
  readonly time: PlainTime;

  constructor(date: PlainDate, time?: PlainTime) {
    this.date = date;
    this.time = time ?? new PlainTime();
  }

  static parse(s: string): PlainDateTime {
    const reader = new Reader(s);
    const date = reader.date();
    const isAlone = reader.isAtEnd();
    const time = !isAlone && reader.hasTimeMark() ? reader.time() : null;
    if (date === null || (time === null && !isAlone) || !reader.isAtEnd()) {
      throw notA("a date and a time as in ISO 8601", s);
    }
    const day = dateOf(daysOf(date.year, date.month, date.day));
    return new PlainDateTime(day, time === null ? undefined : timeAt(time.second, time.nanos));
  }

  add(
    p: { years?: i32; months?: i32; days?: i32; hours?: i32; minutes?: i32; seconds?: i32 },
  ): PlainDateTime {
    const second = secondOf(this.time) + secondsIn(p);
    const days = floorDiv(second, SECONDS_PER_DAY) + (p.days ?? 0);
    const date = movedDate(this.date, monthsIn(p), days, "constrain");
    return new PlainDateTime(date, timeAt(floorMod(second, SECONDS_PER_DAY), this.time.nanosecond));
  }

  compare(o: PlainDateTime): -1 | 0 | 1 {
    const dates = this.date.compare(o.date);
    return dates === 0 ? this.time.compare(o.time) : dates;
  }

  toZoned(zone: TimeZone | string, disambiguation: Disambiguation = "compatible"): ZonedDateTime {
    return zonedFrom(zoneOf(zone), this, disambiguation);
  }

  toString(): string {
    return `${this.date.toString()}T${this.time.toString()}`;
  }

  toJSON(): string {
    return this.toString();
  }

  format(pattern: string, locale?: string): string {
    return formatted(pattern, { date: this.date, time: this.time }, locale);
  }
}

/** The seconds of the exact units of an amount. */
export function secondsIn(p: DateTimeAmount): i64 {
  const hours: i64 = p.hours ?? 0;
  const minutes: i64 = p.minutes ?? 0;
  return hours * SECONDS_PER_HOUR + minutes * SECONDS_PER_MINUTE + (p.seconds ?? 0);
}

readAsText("PlainDate", (text) => PlainDate.parse(text));
readAsText("PlainTime", (text) => PlainTime.parse(text));
readAsText("PlainDateTime", (text) => PlainDateTime.parse(text));
