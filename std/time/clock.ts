// The clock that every function of the module reads.
// @internal

import { type Instant, instantOf } from "./instant.ts";
import { timeMonotonic, timeNow } from "./native.ts";
import { type Timestamp, timestampOf } from "./timestamp.ts";

/** The nanoseconds of the two clocks: since the epoch, and those of the one that never goes back. */
export interface ClockSource {
  now(): i64;
  monotonic(): i64;
  /**
   * Calls `end` when the clock that never goes back is at `time`. What it gives takes the wait away. One that is apart is
   * none of those that a test leaves. Without this the waits go by the timers of the machine.
   */
  readonly wait?: (time: i64, end: () => void, isApart: boolean) => () => void;
}

let source: ClockSource | null = null;

/** Puts a clock in place of those of the system, or these back with `null`: for `rt:test`. */
export function replaceClock(replacement: ClockSource | null): void {
  source = replacement;
}

/** The clock that is in place of those of the system. */
export function replacedClock(): ClockSource | null {
  return source;
}

/** The nanoseconds since the epoch. */
export function realNanos(): i64 {
  return source === null ? timeNow() : source.now();
}

export function monotonicNanos(): i64 {
  return source === null ? timeMonotonic() : source.monotonic();
}

/** The last time of a clock, which is that of what never ends. */
const LAST: i64 = 9_223_372_036_854_775_807;

/** The time of the clock `wait` nanoseconds after `time`, or the last one when it is past it. */
export function nanosAfter(time: i64, wait: i64): i64 {
  return wait < LAST - time ? time + wait : LAST;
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
