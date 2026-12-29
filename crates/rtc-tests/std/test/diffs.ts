// What a question that fails says (055 FR-003).

import { expect, ExpectationError } from "rt:test";

function said(ask: () => void): string {
  try {
    ask();
    return "nothing";
  } catch (error) {
    return error instanceof ExpectationError ? `[${error.code}] ${error.message}` : "another error";
  }
}

const user = { name: "Ana", roles: ["admin", "editor"], address: { city: "Lugo", "post-code": 27001 } };

export function run(): string {
  return [
    said(() => expect(1).toBe(2)),
    said(() => expect("a").not.toBe("a")),
    said(() => expect([1]).toBe([1])),
    said(() => expect(user).toEqual({ ...user, roles: ["admin"], address: { city: "Vigo", "post-code": 27001 } })),
    said(() => expect(Array.from({ length: 12 }, (_, at) => at)).toEqual([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 12])),
    said(() => expect(new Map([["a", 1]])).toEqual(new Map([["a", 2]]))),
    said(() => expect({ a: -0, b: 5n, c: null }).toEqual({ a: 0, b: 5n, c: null })),
    said(() => expect<string | null>("a").toBeNull()),
    said(() => expect(3).toBeGreaterThan(5)),
    said(() => expect("three").toHaveLength(3)),
    said(() => expect([1, 2]).toContain(3)),
    said(() => expect("word").toMatch(/^x/)),
    said(() => expect(() => {}).toThrow()),
    said(() => expect(() => {
      throw new Error("no luck");
    }).not.toThrow()),
    said(() => expect(() => {
      throw new Error("no luck");
    }).toThrowCode("ERR_A")),
  ].join("\n---\n");
}
