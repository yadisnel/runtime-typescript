// Results of every serializable type of the language.
class Point {
  #label = "p";
  constructor(readonly x: number, readonly y: number) {}
  label(): string { return this.#label; }
}
interface Tree { value: string; children: Tree[] }

export const numbers = comptime(() => [1, 2.5, -0]);
export const pair = comptime((): [string, bigint] => ["a", 10n]);
export const nothing = comptime((): string | null | undefined => null);
export const point = comptime(() => new Point(1, 2));
export const tree = comptime((): Tree => ({ value: "a", children: [{ value: "b", children: [] }] }));
export const map = comptime(() => new Map<string, Set<number>>([["a", new Set([1])]]));
export const day = comptime(() => new Date(0));
export const bytes = comptime(() => new Uint8Array([1, 2, 3]));
