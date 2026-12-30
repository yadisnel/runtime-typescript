// The clock that a test moves (055 FR-004): that of `Date`, of `rt:time` and of the timers.

import { i64 } from "rt:num";

import { floorDiv } from "../time/calendar.ts";
import { replaceClock } from "../time/clock.ts";
import type { Duration } from "../time/duration.ts";
import { nanosOf, Timestamp } from "../time/timestamp.ts";
import { onEnd } from "./mocks.ts";
import {
  testClockPending,
  testClockStart,
  testClockStep,
  testClockStop,
  testWait,
} from "./native.ts";

const NANOS_PER_MILLI: i64 = 1_000_000;
const NANOS_PER_SECOND: i64 = 1_000_000_000;
/** The most timers that `runAll` ends: one that sets another for ever would never let it end. */
const MAX_TIMERS = 100_000;
/** Later than every timer, in milliseconds since the epoch. */
const NEVER: i64 = 8_640_000_000_000_000;

let running: MockClock | null = null;

/** The nanoseconds of an instant since the epoch. */
function sinceEpoch(time: Timestamp): i64 {
  return time.epochSeconds * NANOS_PER_SECOND + nanosOf(time);
}

/**
 * The clock of a test, which moves only when the test says so.
 * @example
 * ```ts
 * import { Duration } from "rt:time";
 * async function skipDay(clock: MockClock): Promise<void> {
 *   await clock.advance(Duration.days(1));
 * }
 * ```
 */
export class MockClock {
  /** The time of the clock, in nanoseconds since the epoch. */
  #nanos: i64;
  /** What the clock that never goes back has shown, in nanoseconds. */
  #passed: i64 = 0;

  constructor(start: i64) {
    this.#nanos = start;
    testClockStart(floorDiv(start, NANOS_PER_MILLI));
    replaceClock({ now: () => this.#nanos, monotonic: () => this.#passed });
  }

  /** Moves the clock forward, and ends each timer on the way at its time. */
  async advance(d: Duration): Promise<void> {
    if (d.totalNanos < 0) {
      throw new RangeError("a clock does not go back; use set");
    }
    await this.#moveTo(this.#nanos + d.totalNanos);
  }

  /** Puts the clock at a time. The timers up to it end; one before the time that it has ends none. */
  async set(t: Timestamp): Promise<void> {
    const to = sinceEpoch(t);
    if (to >= this.#nanos) {
      await this.#moveTo(to);
      return;
    }
    if (testClockPending() > 0) {
      throw new RangeError("the clock goes back while timers wait for it");
    }
    this.#nanos = to;
    testClockStart(floorDiv(to, NANOS_PER_MILLI));
  }

  /** Ends every timer, those that others set too, with the clock at the time of each one. */
  async runAll(): Promise<void> {
    await testWait(0);
    let left = MAX_TIMERS;
    while (testClockPending() > 0) {
      if (left === 0) {
        throw new Error(`the timers do not end: ${MAX_TIMERS} of them ran`);
      }
      left -= 1;
      await this.#step(NEVER);
    }
  }

  async #moveTo(to: i64): Promise<void> {
    // A timer that the test has just asked for in a microtask counts.
    await testWait(0);
    while (await this.#step(floorDiv(to, NANOS_PER_MILLI))) {
      // The next timer, if there is one.
    }
    this.#show(to);
  }

  /** Ends the first timer up to `limit` and lets the program go on, or shows `limit` when there is none and gives false. */
  async #step(limit: i64): Promise<boolean> {
    if (!testClockStep(limit)) {
      return false;
    }
    this.#show(i64(Date.now()) * NANOS_PER_MILLI);
    await testWait(0);
    return true;
  }

  #show(nanos: i64): void {
    if (nanos > this.#nanos) {
      this.#passed += nanos - this.#nanos;
      this.#nanos = nanos;
    }
  }
}

/**
 * Stops the clock of the test that runs, at a time or at the one that it is. It goes on when the test ends.
 * @example
 * ```ts
 * import { sleep } from "rt:timer";
 * import { Duration } from "rt:time";
 * test("an hour goes by at once", async () => {
 *   const clock = mockClock();
 *   const waiting = sleep(Duration.hours(1));
 *   await clock.advance(Duration.hours(1));
 *   await waiting;
 * });
 * ```
 */
export function mockClock(start?: Timestamp): MockClock {
  if (running !== null) {
    throw new Error("the clock of this test is stopped already");
  }
  const clock = new MockClock(sinceEpoch(start ?? Timestamp.now()));
  running = clock;
  onEnd((): string[] => {
    running = null;
    replaceClock(null);
    testClockStop();
    return [];
  });
  return clock;
}
