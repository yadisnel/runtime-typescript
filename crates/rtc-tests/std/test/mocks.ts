// A function that notes its calls (055 FR-001).

import { expect, mockFn } from "rt:test";

function twice(f: (text: string, times: number) => string): string {
  return f("a", 1) + f("b", 2);
}

export function run(): string {
  const repeated = mockFn((text: string, times: number) => text.repeat(times));
  const first = twice(repeated.fn);
  expect(repeated.calls).toEqual([["a", 1], ["b", 2]]);
  expect(repeated.returns).toEqual(["a", "bb"]);
  repeated.mockImplementation((text) => text.toUpperCase());
  const second = twice(repeated.fn);
  const empty = mockFn<[number], string>();
  expect(() => empty.fn(1)).toThrow("no implementation");
  expect(empty.calls).toHaveLength(1);
  return `${first} ${second} ${repeated.calls.length}`;
}
