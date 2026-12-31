// The hooks of a file and of a group, and what a test puts in the place of the clock, a server and a function.
import { HashMap } from "rt:collections";
import {
  afterAll,
  afterEach,
  beforeAll,
  beforeEach,
  describe,
  expect,
  mockClock,
  mockFetch,
  mockFn,
  test,
} from "rt:test";
import { Duration, Timestamp } from "rt:time";

class CodedError extends Error {
  override readonly code = "ERR_CODED";
}

const steps: string[] = [];
const note = (step: string) => (): void => {
  steps.push(step);
};

beforeAll(note("all"));
beforeEach(note("each"));
afterEach(note("after"));
afterAll(() => {
  expect(steps.at(0)).toBe("all");
  const sorted = "after after after after all each each each each end inner inner";
  expect(steps.toSorted().join(" ")).toBe(sorted);
});

test("stops the clock", async () => {
  const clock = mockClock(Timestamp.fromEpochSeconds(1_000_000));
  let rang = false;
  setTimeout(
    () => {
      rang = true;
    },
    3_600_000,
  );
  await clock.advance(Duration.minutes(59));
  expect(rang).toBe(false);
  await clock.advance(Duration.minutes(1));
  expect(rang).toBe(true);
  expect(Date.now()).toBe(1_003_600_000);
});

describe("in a group", () => {
  beforeEach(note("inner"));
  afterAll(note("end"));

  test("answers in place of a server", async () => {
    const mock = mockFetch(
      new HashMap([["https://example.com/*", () => new Response("not the server")]]),
    );
    const answer = await fetch("https://example.com/users");
    expect(await answer.text()).toBe("not the server");
    expect(mock.calls).toHaveLength(1);
  });

  test("notes the calls", () => {
    const double = mockFn((value: i32) => value * 2);
    expect([double.fn(1), double.fn(2)]).toEqual([2, 4]);
    expect(double.calls).toEqual([[1], [2]]);
  });
});

test("reads the code of an error", () => {
  expect(() => {
    throw new CodedError("wrong");
  }).toThrowCode("ERR_CODED");
});
