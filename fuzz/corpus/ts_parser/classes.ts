import type { A } from "./a.ts";
@sealed
export abstract class Box<in out T extends object = {}> extends Base<T> implements A {
  static #count = 0;
  declare readonly name?: string;
  accessor size: number = 1_000;
  constructor(private value: T, ...rest: [a: number, b?: string]) { super(); }
  get item(): T | undefined { return this?.value ?? undefined; }
  async *each<const K extends keyof T>(this: Box<T>, key: K): AsyncGenerator<T[K]> { yield* []; }
  static { Box.#count ||= 0x1fn as unknown as number; }
}
type Name<T> = T extends `a${infer R extends string}` ? { readonly [K in keyof T as `get${R}`]-?: T[K] } : never;
enum Kind { One = 1 << 2, Two = "two" }
function isText(value: unknown): asserts value is string { if (typeof value !== "string") throw new Error(); }
label: for await (const [a, { b = 1, ...c }] of list) { if (/[/]\/(?<y>.)/giu.test(a!)) continue label; }
export default <T,>(x: T) => x satisfies T;
