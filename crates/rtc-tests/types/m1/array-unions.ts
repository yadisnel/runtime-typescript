const a: [number, string] | undefined = [1, "a"];
const b: [number, string] | undefined = [1, 2];
const c: number[] | string = [1, "a"];
const d: [number, string] | null = [1];
const e: string[] | { size: number } = ["a", 1];
const f: string[] | { length: number } = [1];
const g: string[] | number[] = [1, 2];
const h: (string | number)[] | undefined = ["a"];
function take(v: [number, number] | string) { return v; }
take([1, 2]); take([1, "x"]);
const o: { p?: [number, "a" | "b"] | null } = { p: [1, "b"] };
const w: readonly (1 | 2)[] | undefined = [1, 2];
const x: [number, string] | [string, number] = ["a", 1];
function back(): [number, string] | undefined { return [1, "a"]; }
export { a, b, c, d, e, f, g, h, o, w, x, back };
