// @arg: a.test.ts
// @arg: 7
// @arg: ^(leaves|does not|is stopped|has a signal)
// @exits: 1
// A timer that a test leaves is told, and the clock goes on after the test that stopped it.

import { expect, mockClock, test } from "rt:test";
import { file, main } from "rt:test/runner";
import { Timestamp } from "rt:time";
import { deadline } from "rt:timer";

function register(): void {
  file("a.test.ts");
  test("leaves a timer", () => {
    setTimeout(() => {}, 60_000);
  });
  test("does not leave one", () => {
    clearTimeout(setTimeout(() => {}, 60_000));
  });
  test("has a signal with a time", () => {
    // No program can clear these timers.
    expect(AbortSignal.timeout(60_000).aborted || deadline(60_000).aborted).toBe(false);
  });
  test("is stopped", () => {
    mockClock(Timestamp.fromEpochSeconds(0));
    expect(Date.now()).toBe(0);
  });
  test("is not asked for", () => {
    throw new Error("the pattern leaves it out");
  });
}

export async function run(): Promise<string> {
  register();
  await main();
  return "";
}
