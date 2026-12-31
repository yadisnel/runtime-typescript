// The dates of HTTP (RFC 9110) and of mail (RFC 2822 and RFC 5322).

import {
  civilOf,
  daysOf,
  digits,
  floorDiv,
  floorMod,
  SECONDS_PER_DAY,
  SECONDS_PER_HOUR,
  SECONDS_PER_MINUTE,
  small,
} from "./calendar.ts";
import { clock } from "./clock.ts";
import { notA } from "./errors.ts";
import { clockText } from "./plain.ts";
import { Reader, timeFields } from "./read.ts";
import { type Timestamp, timestampOf } from "./timestamp.ts";

const WEEKDAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const FULL_WEEKDAYS = [
  "Monday",
  "Tuesday",
  "Wednesday",
  "Thursday",
  "Friday",
  "Saturday",
  "Sunday",
];
const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
/** The names of zones that RFC 2822 keeps from older mail, each with its hours from UTC. */
const MAIL_ZONES = ["GMT", "UT", "EST", "EDT", "CST", "CDT", "MST", "MDT", "PST", "PDT"];
const MAIL_HOURS: readonly i64[] = [0, 0, -5, -4, -6, -5, -7, -6, -8, -7];
/** The days from a Monday to the epoch. */
const EPOCH_WEEKDAY: i64 = 3;

/** The last text of `formatHttpDate`: servers ask for the same second many times. */
let lastSecond: i64 = 0;
let lastText: string = "Thu, 01 Jan 1970 00:00:00 GMT";

function nameAt(names: readonly string[], place: i64): string {
  return names[small(place)] ?? "";
}

/**
 * The date as the headers of HTTP write it.
 * @example
 * ```ts
 * console.log(formatHttpDate(Timestamp.fromEpochSeconds(0))); // Thu, 01 Jan 1970 00:00:00 GMT
 * ```
 */
export function formatHttpDate(t: Timestamp): string {
  const second = t.epochSeconds;
  if (second !== lastSecond) {
    lastText = httpText(second);
    lastSecond = second;
  }
  return lastText;
}

function httpText(second: i64): string {
  const days = floorDiv(second, SECONDS_PER_DAY);
  const date = civilOf(days);
  const weekday = nameAt(WEEKDAYS, floorMod(days + EPOCH_WEEKDAY, 7));
  const day = `${digits(date.day, 2)} ${nameAt(MONTHS, date.month - 1)} ${digits(date.year, 4)}`;
  return `${weekday}, ${day} ${clockText(timeFields(floorMod(second, SECONDS_PER_DAY), 0))} GMT`;
}

/** The day, the month and the year of a text, and its time in seconds of the day. */
interface Written {
  readonly year: i64;
  readonly month: i64;
  readonly day: i64;
  readonly second: i64;
}

/** `08:49:37`. */
function timeIn(reader: Reader): i64 | null {
  const hour = reader.two(23);
  const minute = hour !== null && reader.eat(":") ? reader.two(59) : null;
  const second = minute !== null && reader.eat(":") ? reader.two(60) : null;
  if (hour === null || minute === null || second === null) {
    return null;
  }
  const whole = second === 60 ? 59 : second;
  return hour * SECONDS_PER_HOUR + minute * SECONDS_PER_MINUTE + whole;
}

/** `06 Nov 1994 08:49:37 GMT`, or `06-Nov-94 08:49:37 GMT` when the weekday is whole. */
function fixdate(reader: Reader, isOld: boolean): Written | null {
  const mark = isOld ? "-" : " ";
  const day = reader.two(31);
  const month = day !== null && reader.eat(mark) ? reader.oneOf(MONTHS) : -1;
  const size = isOld ? 2 : 4;
  const year = month >= 0 && reader.eat(mark) ? reader.number(size, size) : null;
  const second = year !== null && reader.eat(" ") ? timeIn(reader) : null;
  if (day === null || year === null || second === null || !reader.eat(" GMT")) {
    return null;
  }
  return { year: isOld ? nearYear(year) : year, month: month + 1, day, second };
}

/** The year with these two last digits that is at most 50 years ahead. */
function nearYear(year: i64): i64 {
  const today: i64 = civilOf(floorDiv(clock.now().epochSeconds, SECONDS_PER_DAY)).year;
  const inCentury = today - floorMod(today, 100) + year;
  return inCentury > today + 50 ? inCentury - 100 : inCentury;
}

/** `Nov  6 08:49:37 1994`. */
function asctime(reader: Reader): Written | null {
  const month = reader.oneOf(MONTHS);
  if (month < 0 || !reader.eat(" ")) {
    return null;
  }
  const day = reader.eat(" ") ? reader.number(1, 1) : reader.two(31);
  const second = day !== null && reader.eat(" ") ? timeIn(reader) : null;
  const year = second !== null && reader.eat(" ") ? reader.number(4, 4) : null;
  if (day === null || second === null || year === null) {
    return null;
  }
  return { year, month: month + 1, day, second };
}

function httpDate(reader: Reader): Written | null {
  if (reader.oneOf(FULL_WEEKDAYS) >= 0) {
    return reader.eat(", ") ? fixdate(reader, true) : null;
  }
  if (reader.oneOf(WEEKDAYS) < 0) {
    return null;
  }
  if (reader.eat(", ")) {
    return fixdate(reader, false);
  }
  return reader.eat(" ") ? asctime(reader) : null;
}

/**
 * Reads the date of a header of HTTP.
 * @example
 * ```ts
 * const sent = parseHttpDate("Thu, 01 Jan 1970 00:01:00 GMT");
 * console.log(sent.epochSeconds); // 60
 * ```
 */
export function parseHttpDate(s: string): Timestamp {
  const reader = new Reader(s);
  const found = httpDate(reader);
  if (found === null || !reader.isAtEnd()) {
    throw notA("a date of HTTP", s);
  }
  const days = daysOf(found.year, found.month, found.day);
  return timestampOf(days * SECONDS_PER_DAY + found.second, 0);
}

/**
 * `text` with one space for each run of white space and comments in brackets, and none at its ends nor around the colons
 * of the time.
 */
function unfolded(text: string): string {
  let out = "";
  let depth = 0;
  let isEscaped = false;
  for (const c of text) {
    if (isEscaped) {
      isEscaped = false;
    } else if (depth > 0 && c === "\\") {
      isEscaped = true;
    } else if (c === "(") {
      depth += 1;
    } else if (c === ")" && depth > 0) {
      depth -= 1;
      out += " ";
    } else if (depth === 0) {
      out += c === "\t" || c === "\r" || c === "\n" ? " " : c;
    }
  }
  const words = out.split(" ").filter((word) => word !== "");
  return depth > 0 ? "" : words.join(" ").replaceAll(" :", ":").replaceAll(": ", ":");
}

/** The seconds east of UTC of `+0100` or of an old name. */
function mailOffset(reader: Reader): i64 | null {
  const sign = reader.sign();
  if (sign !== 0) {
    const hours = reader.two(99);
    const minutes = hours === null ? null : reader.two(59);
    return hours === null || minutes === null
      ? null
      : sign * (hours * SECONDS_PER_HOUR + minutes * SECONDS_PER_MINUTE);
  }
  const place = reader.oneOf(MAIL_ZONES);
  if (place >= 0) {
    return (MAIL_HOURS[place] ?? 0) * SECONDS_PER_HOUR;
  }
  // The letters of the army were used with both signs, so they are UTC.
  return reader.oneOf([..."ABCDEFGHIKLMNOPQRSTUVWXYZ"]) >= 0 ? 0 : null;
}

/** The year of a text with two, three or more digits. */
function mailYear(reader: Reader): i64 | null {
  const whole = reader.number(4, 6);
  const year = whole ?? reader.number(2, 3);
  if (whole !== null || year === null) {
    return year;
  }
  return year < 50 ? year + 2000 : year + 1900;
}

function mailDate(reader: Reader): i64 | null {
  if (reader.oneOf(WEEKDAYS) >= 0 && !(reader.eat(", ") || reader.eat(",") || reader.eat(" ,"))) {
    return null;
  }
  reader.eat(" ");
  const day = reader.number(1, 2);
  const month = day !== null && reader.eat(" ") ? reader.oneOf(MONTHS) : -1;
  const year = month >= 0 && reader.eat(" ") ? mailYear(reader) : null;
  const hour = year !== null && reader.eat(" ") ? reader.two(23) : null;
  const minute = hour !== null && reader.eat(":") ? reader.two(59) : null;
  if (day === null || year === null || hour === null || minute === null) {
    return null;
  }
  const second = reader.eat(":") ? reader.two(60) : 0;
  const offset = second !== null && reader.eat(" ") ? mailOffset(reader) : null;
  if (second === null || offset === null || !reader.isAtEnd()) {
    return null;
  }
  const time =
    hour * SECONDS_PER_HOUR + minute * SECONDS_PER_MINUTE + (second === 60 ? 59 : second);
  return daysOf(year, month + 1, day) * SECONDS_PER_DAY + time - offset;
}

/**
 * Reads the date of an email.
 * @example
 * ```ts
 * const sent = parseRfc2822("Thu, 01 Jan 1970 01:00:00 +0100");
 * console.log(sent.epochSeconds); // 0
 * ```
 */
export function parseRfc2822(s: string): Timestamp {
  const second = mailDate(new Reader(unfolded(s)));
  if (second === null) {
    throw notA("a date as in RFC 2822", s);
  }
  return timestampOf(second, 0);
}
