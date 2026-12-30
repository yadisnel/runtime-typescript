// How a test waits for a page (055 FR-012): it asks again and again on a clock that `mockClock` does not stop.

import { i64 } from "rt:num";

import { browserError } from "../errors.ts";
import { testTime, testWait } from "../native.ts";
import { timeLeft } from "../report.ts";

/** The milliseconds between two questions. */
const STEP: i64 = 20;
const LONGEST = 5000;
/** What is left of the test after a wait, so that it says what it waited for. */
const MARGIN = 250;
const NANOS_PER_MILLI = 1e6;

/** The milliseconds since a time of `testTime`. */
export function since(start: number): number {
  return (testTime() - start) / NANOS_PER_MILLI;
}

/** Asks until there is an answer. `ask` gives a text with what is missing until then, and `late` throws it. */
export async function waited<T extends object>(
  ask: () => Promise<T | string>,
  late: (missing: string) => Error,
): Promise<T> {
  const start = testTime();
  const limit = Math.max(Math.min(LONGEST, timeLeft() - MARGIN), 0);
  while (true) {
    const answer = await ask();
    if (typeof answer !== "string") {
      return answer;
    }
    if (since(start) >= limit) {
      throw late(answer);
    }
    await testWait(STEP);
  }
}

/** The error of an action that could not be done in its time. */
export function lateAction(action: string): (missing: string) => Error {
  return (missing) => browserError(`${action}: ${missing}`);
}
