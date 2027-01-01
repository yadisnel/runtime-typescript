// A mock, whose arguments are a tuple, in a program that goes over maps: an entry of one is a tuple, and could be a list.
import { mockFn } from "rt:test";

type Json = null | number | string | Json[] | Members;

class Members {
  readonly #members: Map<string, Json>;

  constructor(members: Map<string, Json>) {
    this.#members = members;
  }

  values(): unknown[] {
    const values: unknown[] = [];
    for (const value of this.#members.values()) {
      values.push(value);
    }
    return values;
  }
}

export function run(): string {
  const add = mockFn((a: number, b: number) => a + b);
  const members = new Members(new Map<string, Json>([["id", 1], ["tags", ["x", "y"]]]));
  let sum = add.fn(1, 2);
  for (const [root, square] of new Map<number, number>([[2, 4], [3, 9]]).entries()) {
    sum += root + square;
  }
  return `${sum} ${add.calls[0]?.join()} ${JSON.stringify(members.values())}`;
}
