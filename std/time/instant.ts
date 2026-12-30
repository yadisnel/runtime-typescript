// `Instant` (028): a point of a clock that never goes back, to measure how long something takes.

import { order } from "./calendar.ts";
import { monotonicNanos } from "./clock.ts";
import { type Duration, durationBetween } from "./duration.ts";
import { outOfRange } from "./errors.ts";
import { addOrNull, subOrNull } from "./native.ts";

let made: (nanos: i64) => Instant;

/** The instant at which the clock shows some nanoseconds. */
export function instantOf(nanos: i64): Instant {
  return made(nanos);
}

function moved(nanos: i64, by: i64): Instant {
  const to = addOrNull<i64>(nanos, by);
  if (to === null) {
    throw outOfRange("The instant does not fit in 64 bits of nanoseconds");
  }
  return made(to);
}

/**
 * A reading of a clock that never goes back: use it to measure how long something takes.
 * @example
 * ```ts
 * const start = Instant.now();
 * const spent = start.elapsed();
 * console.log(spent.isNegative()); // false
 * ```
 */
export class Instant {
  readonly #nanos: i64;

  static {
    made = (nanos) => new Instant(nanos);
  }

  private constructor(nanos: i64) {
    this.#nanos = nanos;
  }

  static now(): Instant {
    return new Instant(monotonicNanos());
  }

  elapsed(): Duration {
    return Instant.now().since(this);
  }

  since(earlier: Instant): Duration {
    return durationBetween(subOrNull<i64>(this.#nanos, earlier.#nanos));
  }

  add(d: Duration): Instant {
    return moved(this.#nanos, d.totalNanos);
  }

  sub(d: Duration): Instant {
    return moved(this.#nanos, -d.totalNanos);
  }

  compare(o: Instant): -1 | 0 | 1 {
    return order(this.#nanos, o.#nanos);
  }
}
