// The questions of `expect` that a value answers (055 FR-003), and their opposites.

import { BTreeMap, HashMap, HashSet } from "rt:collections";
import { expect } from "rt:test";

class Point {
  readonly x: number;
  readonly y: number | undefined;

  constructor(x: number, y?: number) {
    this.x = x;
    this.y = y;
  }
}

interface Node {
  name: string;
  next: Node | null;
}

function ring(name: string): Node {
  const node: Node = { name, next: null };
  node.next = node;
  return node;
}

function failing(code: string): () => void {
  return () => {
    const error = new Error("it broke");
    error.code = code;
    throw error;
  };
}

function sorted(keys: readonly number[]): BTreeMap<number, string> {
  const map = new BTreeMap<number, string>((a, b) => (a < b ? -1 : a > b ? 1 : 0));
  for (const key of keys) {
    map.set(key, `${key}`);
  }
  return map;
}

function equality(): void {
  const list = [1, 2];
  expect(list).toBe(list);
  expect(list).not.toBe([1, 2]);
  expect(Number.NaN).toBe(Number.NaN);
  expect(0).not.toBe(-0);
  expect(list).toEqual([1, 2]);
  expect(list).not.toEqual([2, 1]);
  expect(new Point(1)).toEqual(new Point(1, undefined));
  expect(new Point(1, 2)).not.toEqual(new Point(1, 3));
  expect(ring("a")).toEqual(ring("a"));
  expect(ring("a")).not.toEqual(ring("b"));
  expect(new Date(5)).toEqual(new Date(5));
  expect(new Date(5)).not.toEqual(new Date(6));
  expect(new Uint8Array([1, 2])).toEqual(new Uint8Array([1, 2]));
  expect(new Uint8Array([1, 2])).not.toEqual(new Uint8Array([1, 3]));
  expect(new Error("a")).toEqual(new Error("a"));
  expect(new Error("a")).not.toEqual(new Error("b"));
}

function collections(): void {
  expect(new Map([["a", [1]], ["b", [2]]])).toEqual(new Map([["b", [2]], ["a", [1]]]));
  expect(new Map([["a", 1]])).not.toEqual(new Map([["a", 2]]));
  expect(new Set(["a", "b"])).toEqual(new Set(["b", "a"]));
  expect(new Set(["a"])).not.toEqual(new Set(["a", "b"]));
  expect(new HashMap([["a", 1]])).toEqual(new HashMap([["a", 1]]));
  expect(new HashSet([1, 2])).toEqual(new HashSet([2, 1]));
  expect(sorted([1, 2])).toEqual(sorted([2, 1]));
  expect(new Set(["a", "b"])).toContain("b");
  expect(new Set(["a", "b"])).toHaveLength(2);
}

function parts(): void {
  const user = { name: "Ana", address: { city: "Lugo", street: "Rúa Nova" }, tags: ["a", "b"] };
  expect(user).toMatchObject({ address: { city: "Lugo" } });
  expect(user).not.toMatchObject({ address: { city: "Vigo" } });
  expect(user).not.toMatchObject({ tags: ["a"] });
  expect({ a: 1 }).toStrictEqual({ a: 1 });
}

function values(): void {
  const nothing: string | null = null;
  const missing: string | undefined = undefined;
  expect<string | null>(nothing).toBeNull();
  expect<string | undefined>(missing).toBeUndefined();
  expect("a").toBeDefined();
  expect("a").toBeTruthy();
  expect("").toBeFalsy();
  expect(0).toBeFalsy();
  expect([]).toBeTruthy();
  expect(3).toBeGreaterThan(2);
  expect(3).toBeGreaterThanOrEqual(3);
  expect(3).not.toBeGreaterThan(3);
  expect(10n).toBeLessThan(11);
  expect(10n).toBeLessThanOrEqual(10n);
  expect(0.1 + 0.2).toBeCloseTo(0.3);
  expect(0.1 + 0.2).toBeCloseTo(0.3, 10);
  expect(1).not.toBeCloseTo(1.01);
  expect("a word").toContain("wor");
  expect([{ a: 1 }]).toContain({ a: 1 });
  expect([1, 2]).not.toContain(3);
  expect("four").toHaveLength(4);
  expect("a word").toMatch(/w.rd$/);
  expect("a word").toMatch("word");
  expect("a word").not.toMatch(/^word/);
}

async function rejects(): Promise<void> {
  await expect(Promise.resolve([1])).resolves.toEqual([1]);
  await expect(Promise.resolve(1)).not.resolves.toBe(2);
  await expect(Promise.reject(new Error("no luck"))).rejects.toThrow("luck");
  await expect(Promise.resolve(1)).not.rejects.toThrow();
}

export async function run(): Promise<string> {
  equality();
  collections();
  parts();
  values();
  expect(failing("ERR_A")).toThrow();
  expect(failing("ERR_A")).toThrow("broke");
  expect(failing("ERR_A")).toThrow(/^it/);
  expect(failing("ERR_A")).not.toThrow("other");
  expect(failing("ERR_A")).toThrowCode("ERR_A");
  expect(failing("ERR_A")).not.toThrowCode("ERR_B");
  expect(() => {}).not.toThrow();
  await rejects();
  return "every question has its answer";
}
