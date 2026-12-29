// @arg: a.test.ts
// @arg: 7
// @arg: ^(leaves|does not|is stopped)
// @exits: 1
// A timer that a test leaves is told, and the clock goes on after the test that stopped it (055 edge cases).

import { expect, mockClock, test } from "rt:test";
import { file, main } from "rt:test/runner";
import { Timestamp } from "rt:time";

function register(): void {
  file("a.test.ts");
  test("leaves a timer", () => {
    setTimeout(() => {}, 60_000);
  });
  test("does not leave one", () => {
    clearTimeout(setTimeout(() => {}, 60_000));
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
