// `Timestamp` (028): a point in real time, to the nanosecond.

import { readAsText } from "../json/classes.ts";
import {
  civilOf,
  daysOf,
  floorDiv,
  floorMod,
  fractionText,
  NANOS_PER_SECOND,
  order,
  SECONDS_PER_DAY,
} from "./calendar.ts";
import { realNanos } from "./clock.ts";
import { type Duration, durationBetween } from "./duration.ts";
import { notA, outOfRange } from "./errors.ts";
import { addOrNull, mulOrNull, numberOf, wholeOf } from "./native.ts";
import { clockText, dateText } from "./plain.ts";
import { Reader, timeFields } from "./read.ts";
import type { TimeZone } from "./zone.ts";
import { zoneOf } from "./zone.ts";
import { type ZonedDateTime, zonedAt } from "./zoned.ts";

/** The instants go this many seconds from the epoch, as in Temporal. */
const LAST_SECOND: i64 = 8_640_000_000_000;
const MILLIS_PER_SECOND: i64 = 1000;
const NANOS_PER_MILLI: i64 = 1_000_000;

let made: (second: i64, nanos: i64) => Timestamp;
let partOf: (t: Timestamp) => i64;

/** The instant `nanos` after a second since the epoch. */
export function timestampOf(second: i64, nanos: i64): Timestamp {
  const whole = second + floorDiv(nanos, NANOS_PER_SECOND);
  const rest = floorMod(nanos, NANOS_PER_SECOND);
  if (whole < -LAST_SECOND || whole > LAST_SECOND || (whole === LAST_SECOND && rest > 0)) {
    throw outOfRange("The instant is more than 100,000,000 days away from 1970-01-01");
  }
  return made(whole, rest);
}

/** The nanoseconds of an instant after its second. */
export function nanosOf(t: Timestamp): i64 {
  return partOf(t);
}

function moved(second: i64, nanos: i64, by: i64): Timestamp {
  const whole = floorDiv(by, NANOS_PER_SECOND);
  return timestampOf(second + whole, nanos + floorMod(by, NANOS_PER_SECOND));
}

/**
 * A moment, the same in every zone, exact to the nanosecond.
 * @example
 * ```ts
 * const created = Timestamp.parse("2026-03-10T09:30:00Z");
 * console.log(created.add(Duration.hours(1)).toString()); // 2026-03-10T10:30:00Z
 * ```
 */
export class Timestamp {
  readonly epochSeconds: i64;
  readonly #nanos: i64;

  static {
    made = (second, nanos) => new Timestamp(second, nanos);
    partOf = (t) => t.#nanos;
  }

  private constructor(second: i64, nanos: i64) {
    this.epochSeconds = second;
    this.#nanos = nanos;
  }

  static now(): Timestamp {
    return timestampOf(0, realNanos());
  }

  static fromEpochMillis(ms: i64): Timestamp {
    const second = floorDiv(ms, MILLIS_PER_SECOND);
    return timestampOf(second, floorMod(ms, MILLIS_PER_SECOND) * NANOS_PER_MILLI);
  }

  static fromEpochSeconds(s: i64): Timestamp {
    return timestampOf(s, 0);
  }

  static fromEpochNanos(ns: bigint): Timestamp {
    const perSecond = 1_000_000_000n;
    const rest = ns % perSecond;
    const second = Number((ns - rest) / perSecond);
    if (second > 1e13 || second < -1e13) {
      return timestampOf(LAST_SECOND + 1, 0);
    }
    return timestampOf(wholeOf(second), wholeOf(Number(rest)));
  }

  static parse(s: string): Timestamp {
    const reader = new Reader(s);
    const date = reader.date();
    const time = date !== null && reader.hasTimeMark() ? reader.time() : null;
    const offset = time === null ? null : reader.offset();
    if (date === null || time === null || offset === null || !reader.isAtEnd()) {
      throw notA("a date and a time with an offset as in RFC 3339", s);
    }
    const day = daysOf(date.year, date.month, date.day) * SECONDS_PER_DAY;
    return timestampOf(day + time.second - offset.seconds, time.nanos);
  }

  static fromDate(d: Date): Timestamp {
    const time = d.getTime();
    if (Number.isNaN(time)) {
      throw outOfRange("The date is invalid");
    }
    return Timestamp.fromEpochMillis(wholeOf(time));
  }

  get epochMillis(): i64 {
    return this.epochSeconds * MILLIS_PER_SECOND + floorDiv(this.#nanos, NANOS_PER_MILLI);
  }

  get epochNanos(): bigint {
    return BigInt(numberOf(this.epochSeconds)) * 1_000_000_000n + BigInt(numberOf(this.#nanos));
  }

  add(d: Duration): Timestamp {
    return moved(this.epochSeconds, this.#nanos, d.totalNanos);
  }

  sub(d: Duration): Timestamp {
    return moved(this.epochSeconds, this.#nanos, -d.totalNanos);
  }

  until(o: Timestamp): Duration {
    const seconds = o.epochSeconds - this.epochSeconds;
    const rest = o.#nanos - this.#nanos;
    // Both parts with the same sign: the seconds never go further than the whole duration.
    const carry: i64 = seconds > 0 && rest < 0 ? 1 : seconds < 0 && rest > 0 ? -1 : 0;
    const whole = mulOrNull<i64>(seconds - carry, NANOS_PER_SECOND);
    return durationBetween(
      whole === null ? null : addOrNull<i64>(whole, rest + carry * NANOS_PER_SECOND),
    );
  }

  compare(o: Timestamp): -1 | 0 | 1 {
    const seconds = order(this.epochSeconds, o.epochSeconds);
    return seconds === 0 ? order(this.#nanos, o.#nanos) : seconds;
  }

  toZoned(zone: TimeZone | string): ZonedDateTime {
    return zonedAt(zoneOf(zone), this);
  }

  toString(): string {
    const date = civilOf(floorDiv(this.epochSeconds, SECONDS_PER_DAY));
    const time = timeFields(floorMod(this.epochSeconds, SECONDS_PER_DAY), this.#nanos);
    return `${dateText(date)}T${clockText(time)}${fractionText(this.#nanos)}Z`;
  }

  toJSON(): string {
    return this.toString();
  }

  toDate(): Date {
    return new Date(numberOf(this.epochMillis));
  }
}

readAsText("Timestamp", (text) => Timestamp.parse(text));
