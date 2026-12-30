// `Date` (`contracts/language/api-date.md`): a time value, the milliseconds since the epoch or a NaN. The days and the fields
// of a time are counted here; the time zone, the texts that `parse` reads and the clock come from `native.ts`.
//
// A member that takes fields gets them as a list, since an `undefined` in it is a NaN and a field that is missing is not.

import { DATE, DATE_AND_TIME, instantText, TIME } from "./intl.ts";
import {
  dateNow,
  dateOffset,
  dateParse,
  dateZoneName,
  elementAt,
  mathAbs,
  mathFloor,
  mathTrunc,
  stringPad,
  textOf,
} from "./native.ts";

const MS_PER_SECOND = 1000;
const MS_PER_MINUTE = 60_000;
const MS_PER_HOUR = 3_600_000;
const MS_PER_DAY = 86_400_000;
/** The instants go this far from the epoch. */
const LIMIT = 8.64e15;
/** The days from 1 March of the year 0 to the epoch. */
const DAYS_TO_EPOCH = 719_468;
const DAYS_PER_CENTURIES = 146_097;
const WEEKDAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const INVALID = "Invalid Date";

/** The places of the fields in the lists of `dateFields` and `timeFields`. */
const YEAR = 0;
const MONTH = 1;
const DAY = 2;
const HOURS = 0;
const MINUTES = 1;
const SECONDS = 2;
const MILLISECONDS = 3;

type Fields = readonly (number | undefined)[];

/** `time` as a time value: whole, and a NaN out of the limit. */
function clipped(time: number): number {
  // The sum makes a 0 of a -0.
  return mathAbs(time) <= LIMIT ? mathTrunc(time) + 0 : NaN;
}

function toLocal(time: number): number {
  return time + dateOffset(time, false);
}

function toUtc(local: number): number {
  return local - dateOffset(local, true);
}

function dayOf(time: number): number {
  return mathFloor(time / MS_PER_DAY);
}

/** The day of a date, whose month is from 0 and may be out of the year. */
function dayFrom(year: number, month: number, date: number): number {
  const years = mathFloor(month / 12);
  const inYear = month - years * 12;
  // The years start in March, so a leap day is the last one.
  const start = inYear < 2 ? year + years - 1 : year + years;
  const months = inYear < 2 ? inYear + 10 : inYear - 2;
  const leapDays = mathFloor(start / 4) - mathFloor(start / 100) + mathFloor(start / 400);
  const days = start * 365 + leapDays + mathFloor((months * 153 + 2) / 5) - DAYS_TO_EPOCH;
  return days + date - 1;
}

/** The year, the month from 0 and the day of the month of a time. */
function dateFields(time: number): number[] {
  const days = dayOf(time) + DAYS_TO_EPOCH;
  const centuries = mathFloor(days / DAYS_PER_CENTURIES);
  const day = days - centuries * DAYS_PER_CENTURIES;
  const leapDays = mathFloor(day / 1460) - mathFloor(day / 36_524) + mathFloor(day / 146_096);
  const year = mathFloor((day - leapDays) / 365);
  const inYear = day - (year * 365 + mathFloor(year / 4) - mathFloor(year / 100));
  const months = mathFloor((inYear * 5 + 2) / 153);
  const date = inYear - mathFloor((months * 153 + 2) / 5) + 1;
  const isNext = months >= 10;
  return [year + centuries * 400 + (isNext ? 1 : 0), isNext ? months - 10 : months + 2, date];
}

/** The hours, the minutes, the seconds and the milliseconds of a time. */
function timeFields(time: number): number[] {
  return [hoursOf(time), minutesOf(time), secondsOf(time), millisecondsOf(time)];
}

function hoursOf(time: number): number {
  return mathFloor((time - dayOf(time) * MS_PER_DAY) / MS_PER_HOUR);
}

function minutesOf(time: number): number {
  return mathFloor(time / MS_PER_MINUTE) - mathFloor(time / MS_PER_HOUR) * 60;
}

function secondsOf(time: number): number {
  return mathFloor(time / MS_PER_SECOND) - mathFloor(time / MS_PER_MINUTE) * 60;
}

function millisecondsOf(time: number): number {
  return time - mathFloor(time / MS_PER_SECOND) * MS_PER_SECOND;
}

function weekdayOf(time: number): number {
  // The epoch was a Thursday.
  const days = dayOf(time) + 4;
  return days - mathFloor(days / 7) * 7;
}

/** The field at `place` without its decimals, or `missing` when the list ends before it. */
function field(fields: Fields, place: number, missing: number): number {
  return place < fields.length ? mathTrunc(elementAt(fields, place) ?? NaN) : missing;
}

/** The day and the time of day of these fields. The order of the sums is that of the standard, which a NaN or a number
 * past 2^53 lets see. */
function timeFrom(day: number, fields: readonly number[]): number {
  const hours = elementAt(fields, HOURS) * MS_PER_HOUR;
  const minutes = elementAt(fields, MINUTES) * MS_PER_MINUTE;
  const seconds = elementAt(fields, SECONDS) * MS_PER_SECOND;
  return day * MS_PER_DAY + (hours + minutes + seconds + elementAt(fields, MILLISECONDS));
}

/** The time of a year, a month and what follows them, by a clock in UTC. A year from 0 to 99 is of the 20th century. */
function timeOf(year: number, month: number, rest: Fields): number {
  const whole = mathTrunc(year);
  const full = whole >= 0 && whole <= 99 ? whole + 1900 : whole;
  const time = [field(rest, 1, 0), field(rest, 2, 0), field(rest, 3, 0), field(rest, 4, 0)];
  return timeFrom(dayFrom(full, mathTrunc(month), field(rest, 0, 1)), time);
}

/** `fields` with those of `given` from `first` on, without their decimals. */
function replaced(fields: number[], first: number, given: Fields): number[] {
  const made: number[] = [];
  for (let place = 0; place < fields.length; place += 1) {
    const own = elementAt(fields, place);
    made.push(place < first ? own : field(given, place - first, own));
  }
  return made;
}

/** The time value `time` with other hours, minutes, seconds or milliseconds. */
function withTime(time: number, isLocal: boolean, first: number, given: Fields): number {
  const old = isLocal ? toLocal(time) : time;
  const made = timeFrom(dayOf(old), replaced(timeFields(old), first, given));
  return clipped(isLocal ? toUtc(made) : made);
}

/** The time value `time` with another year, month or day of the month. */
function withDate(time: number, isLocal: boolean, first: number, given: Fields): number {
  // Only another year makes a date of an invalid one, from the first day of the epoch.
  const isNew = first === YEAR && time !== time;
  const old = isNew ? 0 : isLocal ? toLocal(time) : time;
  const date = replaced(dateFields(old), first, given);
  const day = dayFrom(elementAt(date, YEAR), elementAt(date, MONTH), elementAt(date, DAY));
  const made = day * MS_PER_DAY + (old - dayOf(old) * MS_PER_DAY);
  return clipped(isLocal ? toUtc(made) : made);
}

function digits(value: number, length: number): string {
  return stringPad(textOf(mathAbs(value)), length, "0", false);
}

/** `Tue`, `Dec`. */
function nameIn(names: readonly string[], place: number): string {
  return elementAt(names, place);
}

/** The year with four digits at least, and its sign when it is before the year 0. */
function yearText(year: number): string {
  return year < 0 ? "-" + digits(year, 4) : digits(year, 4);
}

/** `18:45:06`. */
function clockText(time: number): string {
  return `${digits(hoursOf(time), 2)}:${digits(minutesOf(time), 2)}:${digits(secondsOf(time), 2)}`;
}

/** `Tue Dec 22 2026`. */
function dateText(local: number): string {
  const date = dateFields(local);
  const month = nameIn(MONTHS, elementAt(date, MONTH));
  const day = digits(elementAt(date, DAY), 2);
  return `${nameIn(WEEKDAYS, weekdayOf(local))} ${month} ${day} ${yearText(elementAt(date, YEAR))}`;
}

/** `18:45:06 GMT+0100 (Central European Standard Time)`. */
function timeText(time: number): string {
  const offset = dateOffset(time, false);
  const minutes = mathFloor(mathAbs(offset) / MS_PER_MINUTE);
  const hours = mathFloor(minutes / 60);
  const sign = offset < 0 ? "-" : "+";
  const zone = `GMT${sign}${digits(hours, 2)}${digits(minutes - hours * 60, 2)}`;
  return `${clockText(time + offset)} ${zone} (${dateZoneName(time)})`;
}

export class Date {
  #time: number;

  constructor(value?: number | string | Date, month?: number, ...rest: (number | undefined)[]) {
    if (month !== undefined) {
      this.#time = typeof value === "number" ? clipped(toUtc(timeOf(value, month, rest))) : NaN;
    } else if (value === undefined) {
      this.#time = dateNow();
    } else if (typeof value === "number") {
      this.#time = clipped(value);
    } else if (typeof value === "string") {
      this.#time = dateParse(value);
    } else {
      this.#time = value.#time;
    }
  }

  static now(): number {
    return dateNow();
  }

  static parse(text: string): number {
    return dateParse(text);
  }

  static UTC(year: number, ...rest: (number | undefined)[]): number {
    const month = field(rest, 0, 0);
    const others: (number | undefined)[] = [];
    for (let place = 1; place < rest.length; place += 1) {
      others.push(elementAt(rest, place));
    }
    return clipped(timeOf(year, month, others));
  }

  getDate(): number {
    return elementAt(dateFields(toLocal(this.#time)), DAY);
  }

  getUTCDate(): number {
    return elementAt(dateFields(this.#time), DAY);
  }

  getDay(): number {
    return weekdayOf(toLocal(this.#time));
  }

  getUTCDay(): number {
    return weekdayOf(this.#time);
  }

  getFullYear(): number {
    return elementAt(dateFields(toLocal(this.#time)), YEAR);
  }

  getUTCFullYear(): number {
    return elementAt(dateFields(this.#time), YEAR);
  }

  getHours(): number {
    return hoursOf(toLocal(this.#time));
  }

  getUTCHours(): number {
    return hoursOf(this.#time);
  }

  getMilliseconds(): number {
    return millisecondsOf(toLocal(this.#time));
  }

  getUTCMilliseconds(): number {
    return millisecondsOf(this.#time);
  }

  getMinutes(): number {
    return minutesOf(toLocal(this.#time));
  }

  getUTCMinutes(): number {
    return minutesOf(this.#time);
  }

  getMonth(): number {
    return elementAt(dateFields(toLocal(this.#time)), MONTH);
  }

  getUTCMonth(): number {
    return elementAt(dateFields(this.#time), MONTH);
  }

  getSeconds(): number {
    return secondsOf(toLocal(this.#time));
  }

  getUTCSeconds(): number {
    return secondsOf(this.#time);
  }

  getTime(): number {
    return this.#time;
  }

  getTimezoneOffset(): number {
    return (this.#time - toLocal(this.#time)) / MS_PER_MINUTE;
  }

  setDate(...values: (number | undefined)[]): number {
    this.#time = withDate(this.#time, true, DAY, values);
    return this.#time;
  }

  setUTCDate(...values: (number | undefined)[]): number {
    this.#time = withDate(this.#time, false, DAY, values);
    return this.#time;
  }

  setFullYear(...values: (number | undefined)[]): number {
    this.#time = withDate(this.#time, true, YEAR, values);
    return this.#time;
  }

  setUTCFullYear(...values: (number | undefined)[]): number {
    this.#time = withDate(this.#time, false, YEAR, values);
    return this.#time;
  }

  setHours(...values: (number | undefined)[]): number {
    this.#time = withTime(this.#time, true, HOURS, values);
    return this.#time;
  }

  setUTCHours(...values: (number | undefined)[]): number {
    this.#time = withTime(this.#time, false, HOURS, values);
    return this.#time;
  }

  setMilliseconds(...values: (number | undefined)[]): number {
    this.#time = withTime(this.#time, true, MILLISECONDS, values);
    return this.#time;
  }

  setUTCMilliseconds(...values: (number | undefined)[]): number {
    this.#time = withTime(this.#time, false, MILLISECONDS, values);
    return this.#time;
  }

  setMinutes(...values: (number | undefined)[]): number {
    this.#time = withTime(this.#time, true, MINUTES, values);
    return this.#time;
  }

  setUTCMinutes(...values: (number | undefined)[]): number {
    this.#time = withTime(this.#time, false, MINUTES, values);
    return this.#time;
  }

  setMonth(...values: (number | undefined)[]): number {
    this.#time = withDate(this.#time, true, MONTH, values);
    return this.#time;
  }

  setUTCMonth(...values: (number | undefined)[]): number {
    this.#time = withDate(this.#time, false, MONTH, values);
    return this.#time;
  }

  setSeconds(...values: (number | undefined)[]): number {
    this.#time = withTime(this.#time, true, SECONDS, values);
    return this.#time;
  }

  setUTCSeconds(...values: (number | undefined)[]): number {
    this.#time = withTime(this.#time, false, SECONDS, values);
    return this.#time;
  }

  setTime(time: number): number {
    this.#time = clipped(time);
    return this.#time;
  }

  toISOString(): string {
    const time = this.#time;
    if (time !== time) {
      const error = new RangeError("The date is invalid");
      error.code = "ERR_DATE_INVALID";
      throw error;
    }
    const date = dateFields(time);
    const year = elementAt(date, YEAR);
    const isShort = year >= 0 && year <= 9999;
    const yearPart = isShort ? digits(year, 4) : (year < 0 ? "-" : "+") + digits(year, 6);
    const month = digits(elementAt(date, MONTH) + 1, 2);
    const day = digits(elementAt(date, DAY), 2);
    return `${yearPart}-${month}-${day}T${clockText(time)}.${digits(millisecondsOf(time), 3)}Z`;
  }

  toJSON(): string {
    return this.toISOString();
  }

  toString(): string {
    const time = this.#time;
    return time === time ? `${dateText(toLocal(time))} ${timeText(time)}` : INVALID;
  }

  toLocaleString(locales?: Intl.LocalesArgument, options?: Intl.DateTimeFormatOptions): string {
    const time = this.#time;
    return time === time ? instantText(DATE_AND_TIME, time, locales, options) : INVALID;
  }

  toLocaleDateString(locales?: Intl.LocalesArgument, options?: Intl.DateTimeFormatOptions): string {
    const time = this.#time;
    return time === time ? instantText(DATE, time, locales, options) : INVALID;
  }

  toLocaleTimeString(locales?: Intl.LocalesArgument, options?: Intl.DateTimeFormatOptions): string {
    const time = this.#time;
    return time === time ? instantText(TIME, time, locales, options) : INVALID;
  }

  toDateString(): string {
    const time = this.#time;
    return time === time ? dateText(toLocal(time)) : INVALID;
  }

  toTimeString(): string {
    const time = this.#time;
    return time === time ? timeText(time) : INVALID;
  }

  toUTCString(): string {
    const time = this.#time;
    if (time !== time) {
      return INVALID;
    }
    const date = dateFields(time);
    const month = nameIn(MONTHS, elementAt(date, MONTH));
    const day = `${digits(elementAt(date, DAY), 2)} ${month} ${yearText(elementAt(date, YEAR))}`;
    return `${nameIn(WEEKDAYS, weekdayOf(time))}, ${day} ${clockText(time)} GMT`;
  }

  valueOf(): number {
    return this.#time;
  }
}
