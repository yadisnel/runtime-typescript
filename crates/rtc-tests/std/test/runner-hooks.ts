// @arg: a.test.ts
// @arg: 0
// @exits: 1
// A hook that fails after a test, or after all of them, leaves the others to run: they close what the test opened.

import { afterAll, afterEach, beforeEach, describe, test } from "rt:test";
import { file, main } from "rt:test/runner";

function register(): void {
  file("a.test.ts");
  afterEach(() => console.log("the outer one closes"));
  afterAll(() => {
    throw new Error("the end is wrong");
  });
  afterAll(() => console.log("the last one closes"));
  describe("a suite", () => {
    beforeEach(() => {
      throw new Error("nothing to test");
    });
    beforeEach(() => console.log("wrong: nothing goes on after a hook that fails before a test"));
    afterEach(() => {
      throw new Error("it does not close");
    });
    test("does not run", () => console.log("wrong: the test runs"));
  });
}

export async function run(): Promise<string> {
  register();
  await main();
  return "";
}
