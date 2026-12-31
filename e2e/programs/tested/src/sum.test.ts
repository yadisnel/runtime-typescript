import { expect, test } from "rt:test";

import { sum } from "./sum.ts";

test("adds", () => {
  expect(sum(1, 2)).toBe(3);
});

test("adds wrong", () => {
  expect({ total: sum(1, 2) }).toEqual({ total: 4 });
});
