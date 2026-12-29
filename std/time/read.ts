// Reads the texts of ISO 8601, RFC 3339 and RFC 9557, and the pieces that the other formats of dates share. A read that
// does not find what it asks gives `null`.

import { SECONDS_PER_HOUR, SECONDS_PER_MINUTE, small } from "./calendar.ts";
import { quotientOf, wholeOf } from "./native.ts";

const CODE_0 = 48;
const CODE_9 = 57;
const FRACTION_DIGITS = 9;

/** A date as a text has it, which the calendar may not have. */
interface DateParts {
  readonly year: i64;
  readonly month: i64;
  readonly day: i64;
}

interface TimeParts {
  /** The seconds of the day. */
  readonly second: i64;
  readonly nanos: i64;
}

export interface OffsetParts {
  readonly seconds: i64;
  /** Whether the text is `Z`, which says nothing of the clocks of a place. */
  readonly isZulu: boolean;
  /** Whether the text has the seconds. */
  readonly isExact: boolean;
}

export class Reader {
  #at: number = 0;
  readonly #text: string;

  constructor(text: string) {
    this.#text = text;
  }

  isAtEnd(): boolean {
    return this.#at >= this.#text.length;
  }

  /** Moves past `part` when it comes next. */
  eat(part: string): boolean {
    if (!this.#text.startsWith(part, this.#at)) {
      return false;
    }
    this.#at += part.length;
    return true;
  }

  /** The text up to `end`, which is read too. */
  until(end: string): string | null {
    const place = this.#text.indexOf(end, this.#at);
    if (place < 0) {
      return null;
    }
    const found = this.#text.slice(this.#at, place);
    this.#at = place + end.length;
    return found;
  }

  /** How many digits come next, up to `most`. */
  #digitsAhead(most: number): number {
    let count = 0;
    while (count < most) {
      const code = this.#text.charCodeAt(this.#at + count);
      if (!(code >= CODE_0 && code <= CODE_9)) {
        break;
      }
      count += 1;
    }
    return count;
  }

  /** The number of `least` to `most` digits. */
  number(least: number, most: number): i64 | null {
    const count = this.#digitsAhead(most);
    if (count < least) {
      return null;
    }
    let value: i64 = 0;
    for (let place = 0; place < count; place += 1) {
      value = value * 10 + digitAt(this.#text, this.#at + place);
    }
    this.#at += count;
    return value;
  }

  /** Two digits up to `last`. */
  two(last: i64): i64 | null {
    const value = this.number(2, 2);
    return value === null || value > last ? null : value;
  }

  /** 1 for a `+`, -1 for a `-` and 0 for neither. */
  sign(): i64 {
    if (this.eat("+")) {
      return 1;
    }
    return this.eat("-") ? -1 : 0;
  }

  /** The place in `names` of the one that comes next, or -1. */
  oneOf(names: readonly string[]): i32 {
    let place: i32 = 0;
    for (const name of names) {
      if (this.eat(name)) {
        return place;
      }
      place += 1;
    }
    return -1;
  }

  /** `2026-12-23`, or `+012026-12-23`. */
  date(): DateParts | null {
    const sign = this.sign();
    const size = sign === 0 ? this.number(4, 4) : this.number(6, 6);
    if (size === null || (sign < 0 && size === 0) || !this.eat("-")) {
      return null;
    }
    const month = this.two(12);
    if (month === null || !this.eat("-")) {
      return null;
    }
    const day = this.two(31);
    return day === null ? null : { year: sign < 0 ? -size : size, month, day };
  }

  /** `10:00`, `10:00:00` or `10:00:00.123456789`. A second 60 is the 59, as in Temporal. */
  time(): TimeParts | null {
    const hour = this.two(23);
    if (hour === null || !this.eat(":")) {
      return null;
    }
    const minute = this.two(59);
    if (minute === null) {
      return null;
    }
    const start = hour * SECONDS_PER_HOUR + minute * SECONDS_PER_MINUTE;
    if (!this.eat(":")) {
      return { second: start, nanos: 0 };
    }
    const second = this.two(60);
    const nanos = this.fraction();
    if (second === null || nanos === null) {
      return null;
    }
    return { second: start + (second === 60 ? 59 : second), nanos };
  }

  /** The nanoseconds of the digits after a point, and 0 without one. */
  fraction(): i64 | null {
    if (!this.eat(".") && !this.eat(",")) {
      return 0;
    }
    const count = this.#digitsAhead(FRACTION_DIGITS + 1);
    if (count === 0 || count > FRACTION_DIGITS) {
      return null;
    }
    let value = this.number(count, count) ?? 0;
    for (let place = count; place < FRACTION_DIGITS; place += 1) {
      value *= 10;
    }
    return value;
  }

  /** The letter between a date and a time. */
  hasTimeMark(): boolean {
    return this.eat("T") || this.eat("t") || this.eat(" ");
  }

  /** `Z`, `+01:00`, or `-00:14:44` for an old one. */
  offset(): OffsetParts | null {
    if (this.eat("Z") || this.eat("z")) {
      return { seconds: 0, isZulu: true, isExact: true };
    }
    const sign = this.sign();
    const hours = sign === 0 ? null : this.two(23);
    if (hours === null || !this.eat(":")) {
      return null;
    }
    const minutes = this.two(59);
    if (minutes === null) {
      return null;
    }
    const isExact = this.eat(":");
    const seconds = isExact ? this.two(59) : 0;
    if (seconds === null) {
      return null;
    }
    const size = hours * SECONDS_PER_HOUR + minutes * SECONDS_PER_MINUTE + seconds;
    return { seconds: sign * size, isZulu: false, isExact };
  }
}

/** The digit that is known to be at `place`. */
function digitAt(text: string, place: number): i64 {
  return wholeOf(text.charCodeAt(place) - CODE_0);
}

/** The fields of a `PlainTime` from the seconds and the nanoseconds of a day. */
export interface TimeFields {
  readonly hour: i32;
  readonly minute: i32;
  readonly second: i32;
  readonly nanosecond: i32;
}

export function timeFields(second: i64, nanos: i64): TimeFields {
  const inHour = second % SECONDS_PER_HOUR;
  return {
    hour: small(quotientOf<i64>(second, SECONDS_PER_HOUR)),
    minute: small(quotientOf<i64>(inHour, SECONDS_PER_MINUTE)),
    second: small(inHour % SECONDS_PER_MINUTE),
    nanosecond: small(nanos),
  };
}
