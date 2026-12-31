// How a test waits for a page: it asks again and again on a clock that `mockClock` does not stop.

import { i64 } from "rt:num";

import { browserError } from "../errors.ts";
import { testTime, testWait } from "../native.ts";
import { timeLeft } from "../report.ts";
import { endsBefore } from "../server.ts";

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

/** The milliseconds that an action may take now. */
function longest(): number {
  return Math.max(Math.min(LONGEST, timeLeft() - MARGIN), 0);
}

/** Gives what `work` does, or throws `late` when it takes too long. */
export async function inTime<T>(work: Promise<T>, late: Error): Promise<T> {
  if (await endsBefore(testTime() + longest() * NANOS_PER_MILLI, work)) {
    return await work;
  }
  throw late;
}

/** Asks until there is an answer. `ask` gives a text with what is missing until then, and `late` throws it. */
export async function waited<T extends object>(
  ask: () => Promise<T | string>,
  late: (missing: string) => Error,
): Promise<T> {
  const start = testTime();
  const limit = longest();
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
