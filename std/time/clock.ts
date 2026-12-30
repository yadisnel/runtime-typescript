// The clock that every function of the module reads (028 FR-008).
// @internal

import { type Instant, instantOf } from "./instant.ts";
import { timeMonotonic, timeNow } from "./native.ts";
import { type Timestamp, timestampOf } from "./timestamp.ts";

/** The nanoseconds of the two clocks: since the epoch, and those of the one that never goes back. */
export interface ClockSource {
  now(): i64;
  monotonic(): i64;
}

let source: ClockSource | null = null;

/** Puts a clock in place of those of the system, or these back with `null`: for `rt:test` (055). */
export function replaceClock(replacement: ClockSource | null): void {
  source = replacement;
}

/** The nanoseconds since the epoch. */
export function realNanos(): i64 {
  return source === null ? timeNow() : source.now();
}

export function monotonicNanos(): i64 {
  return source === null ? timeMonotonic() : source.monotonic();
}

/**
 * The clocks of the machine: the time of now, and one that never goes back.
 * @example
 * ```ts
 * console.log(clock.now().epochSeconds > 0); // true
 * ```
 */
export const clock: { now(): Timestamp; monotonic(): Instant } = {
  now(): Timestamp {
    return timestampOf(0, realNanos());
  },
  monotonic(): Instant {
    return instantOf(monotonicNanos());
  },
};
