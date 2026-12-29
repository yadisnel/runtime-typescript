// @arg: a.test.ts
// @arg: 0
// @exits: 1
// The tests of a file with their suites, their hooks and what goes wrong (055 FR-002).

import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, test } from "rt:test";
import { file, main } from "rt:test/runner";
import { Duration } from "rt:time";

const steps: string[] = [];
let tries = 0;

function register(): void {
  file("other.test.ts");
  test("is of another file", () => {
    steps.push("wrong");
  });
  file("a.test.ts");
  beforeAll(() => {
    steps.push("all");
  });
  beforeEach((t) => {
    steps.push(`before ${t.name}`);
  });
  afterEach(() => {
    steps.push("after");
  });
  test("passes", () => {});
  test("fails", () => expect(1).toBe(2));
  test("is skipped", (t) => t.skip("it is slow"));
  test("passes later", async () => {
    tries += 1;
    await Promise.resolve();
    expect(tries).toBe(2);
  }, { retries: 2 });
  test("never ends", () => new Promise<void>(() => {}), { timeout: Duration.millis(20) });
  describe("a suite", () => {
    beforeEach(() => {
      steps.push("inner before");
    });
    test("takes a picture", () => {
      expect({ a: 1 }).toMatchSnapshot();
      expect("text").toMatchSnapshot("named");
    });
    afterAll(() => {
      throw new Error("the end is wrong");
    });
  });
  test("sees the steps", () => expect(steps).toHaveLength(14));
}

export async function run(): Promise<string> {
  register();
  await main();
  return "";
}
