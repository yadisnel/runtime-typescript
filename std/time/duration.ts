// `Duration` (028): a whole number of nanoseconds, up to 292 years.

import { readAsText } from "../json/classes.ts";
import { fractionText, NANOS_PER_SECOND, order, SECONDS_PER_DAY } from "./calendar.ts";
import { notA, outOfRange } from "./errors.ts";
import {
  addOrNull,
  fitting,
  mulOrNull,
  nearest,
  quotientOf,
  remainderOf,
  timeDuration,
} from "./native.ts";

const NANOS_PER_MICRO: i64 = 1000;
const NANOS_PER_MILLI: i64 = 1_000_000;
const NANOS_PER_MINUTE: i64 = 60_000_000_000;
const NANOS_PER_HOUR: i64 = 3_600_000_000_000;
const NANOS_PER_DAY: i64 = SECONDS_PER_DAY * NANOS_PER_SECOND;
/** The most nanoseconds of a duration, on both sides of 0. */
const MOST: i64 = 9_223_372_036_854_775_807;
/** What `timeDuration` gives for a text that is no duration. */
const NO_DURATION: i64 = -9_223_372_036_854_775_808;
const TOO_LONG: i64 = -9_223_372_036_854_775_807;

type Count = i64 | f64;

let made: (nanos: i64) => Duration;

/** The duration of some nanoseconds. */
function durationOf(nanos: i64): Duration {
  return made(nanos);
}

function tooLong(): RangeError {
  return outOfRange("The duration does not fit in 64 bits of nanoseconds");
}

function checked(nanos: i64 | null): Duration {
  if (nanos === null || nanos < -MOST) {
    throw tooLong();
  }
  return made(nanos);
}

/** The duration from an instant to another; `null` when it does not fit. */
export function durationBetween(nanos: i64 | null): Duration {
  if (nanos === null || nanos < -MOST) {
    throw outOfRange("The time between the instants does not fit in 64 bits of nanoseconds");
  }
  return made(nanos);
}

/** `count` times a unit, to the nearest nanosecond. */
function times(count: Count, unit: i64): Duration {
  const whole = fitting<Count, i64>(count);
  if (whole === null) {
    throw tooLong();
  }
  const units = mulOrNull<i64>(whole, unit);
  const rest = nearest<Count, f64>(count) - nearest<i64, f64>(whole);
  const part = fitting<f64, i64>(Math.round(rest * nearest<i64, f64>(unit))) ?? 0;
  return checked(units === null ? null : addOrNull<i64>(units, part));
}

/** The nanoseconds nearest to a number. */
function fromNumber(nanos: f64): Duration {
  return checked(fitting<f64, i64>(Math.round(nanos)));
}

/** `1.5` for 1,500 thousandths. */
function decimalText(value: i64, unit: i64): string {
  const rest = remainderOf<i64>(value, unit);
  const nanos = rest * quotientOf<i64>(NANOS_PER_SECOND, unit);
  return `${quotientOf<i64>(value, unit)}${fractionText(nanos)}`;
}

/** The part of a text for the seconds of a duration, `30s`, `1.5ms`, in the greatest unit that it fills. */
function secondsText(nanos: i64): string {
  if (nanos >= NANOS_PER_SECOND) {
    return `${decimalText(nanos, NANOS_PER_SECOND)}s`;
  }
  if (nanos >= NANOS_PER_MILLI) {
    return `${decimalText(nanos, NANOS_PER_MILLI)}ms`;
  }
  return nanos >= NANOS_PER_MICRO ? `${decimalText(nanos, NANOS_PER_MICRO)}us` : `${nanos}ns`;
}

/**
 * A length of time, exact to the nanosecond.
 * @example
 * ```ts
 * const wait = Duration.minutes(1).add(Duration.seconds(30));
 * console.log(wait.totalSeconds()); // 90
 * console.log(wait.toISO()); // PT1M30S
 * ```
 */
export class Duration {
  readonly totalNanos: i64;

  static {
    made = (nanos) => new Duration(nanos);
  }

  static readonly ZERO: Duration = new Duration(0);

  private constructor(nanos: i64) {
    this.totalNanos = nanos;
  }

  static nanos(n: i64 | f64): Duration {
    return times(n, 1);
  }

  static micros(n: i64 | f64): Duration {
    return times(n, NANOS_PER_MICRO);
  }

  static millis(n: i64 | f64): Duration {
    return times(n, NANOS_PER_MILLI);
  }

  static seconds(n: i64 | f64): Duration {
    return times(n, NANOS_PER_SECOND);
  }

  static minutes(n: i64 | f64): Duration {
    return times(n, NANOS_PER_MINUTE);
  }

  static hours(n: i64 | f64): Duration {
    return times(n, NANOS_PER_HOUR);
  }

  static days(n: i64 | f64): Duration {
    return times(n, NANOS_PER_DAY);
  }

  static parse(s: string): Duration {
    const nanos = timeDuration(s);
    if (nanos === NO_DURATION) {
      throw notA("a duration", s);
    }
    if (nanos === TOO_LONG) {
      throw tooLong();
    }
    // The compiler calls this function too, with the nanoseconds of a text that it knows.
    return durationOf(nanos);
  }

  totalMillis(): f64 {
    return nearest<i64, f64>(this.totalNanos) / 1e6;
  }

  totalSeconds(): f64 {
    return nearest<i64, f64>(this.totalNanos) / 1e9;
  }

  add(o: Duration): Duration {
    return checked(addOrNull<i64>(this.totalNanos, o.totalNanos));
  }

  sub(o: Duration): Duration {
    return checked(addOrNull<i64>(this.totalNanos, -o.totalNanos));
  }

  mul(k: f64): Duration {
    const whole = fitting<f64, i64>(k);
    if (whole !== null && nearest<i64, f64>(whole) === k) {
      return checked(mulOrNull<i64>(this.totalNanos, whole));
    }
    return fromNumber(nearest<i64, f64>(this.totalNanos) * k);
  }

  div(k: f64): Duration {
    return fromNumber(nearest<i64, f64>(this.totalNanos) / k);
  }

  compare(o: Duration): -1 | 0 | 1 {
    return order(this.totalNanos, o.totalNanos);
  }

  isZero(): boolean {
    return this.totalNanos === 0;
  }

  isNegative(): boolean {
    return this.totalNanos < 0;
  }

  abs(): Duration {
    return this.totalNanos < 0 ? new Duration(-this.totalNanos) : this;
  }

  toString(): string {
    const nanos = this.totalNanos < 0 ? -this.totalNanos : this.totalNanos;
    if (nanos === 0) {
      return "0s";
    }
    let text = this.totalNanos < 0 ? "-" : "";
    const days = quotientOf<i64>(nanos, NANOS_PER_DAY);
    const hours = quotientOf<i64>(nanos % NANOS_PER_DAY, NANOS_PER_HOUR);
    const minutes = quotientOf<i64>(nanos % NANOS_PER_HOUR, NANOS_PER_MINUTE);
    const rest = nanos % NANOS_PER_MINUTE;
    text += days > 0 ? `${days}d` : "";
    text += hours > 0 ? `${hours}h` : "";
    text += minutes > 0 ? `${minutes}m` : "";
    return rest > 0 ? text + secondsText(rest) : text;
  }

  toISO(): string {
    const nanos = this.totalNanos < 0 ? -this.totalNanos : this.totalNanos;
    if (nanos === 0) {
      return "PT0S";
    }
    const hours = quotientOf<i64>(nanos, NANOS_PER_HOUR);
    const minutes = quotientOf<i64>(nanos % NANOS_PER_HOUR, NANOS_PER_MINUTE);
    const rest = nanos % NANOS_PER_MINUTE;
    const parts = [
      hours > 0 ? `${hours}H` : "",
      minutes > 0 ? `${minutes}M` : "",
      rest > 0 ? `${decimalText(rest, NANOS_PER_SECOND)}S` : "",
    ];
    return `${this.totalNanos < 0 ? "-" : ""}PT${parts.join("")}`;
  }

  toJSON(): string {
    return this.toISO();
  }
}

readAsText("Duration", (text) => Duration.parse(text));
