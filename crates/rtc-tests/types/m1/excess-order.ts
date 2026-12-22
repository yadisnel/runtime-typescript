// A literal with a property that does not fit says so alone; otherwise the first property nobody asked for.
type Box = { a: number; b?: { c: number } };
export const misfit: Box = { a: "x", x: 12, y: 13 };
export const later: Box = { x: 12, a: "x" };
export const inner: Box = { a: 1, b: { c: 1, d: 2, e: 3 }, z: 1 };
export const deepest: Box = { a: 1, b: { c: "a", d: 2 }, z: 1 };
export const first: Box = { a: 1, x: 1, y: 2 };
export const list: Box[] = [
  { a: 1, x: 1, y: 2 },
  { a: 1, x: 1, y: 2 },
];
type Choice = { k: "a"; p: number } | { k: "b"; q: number };
export const choice: Choice = { k: "a", p: "x", q: 1 };

// An error in the body of a function is its own: the property nobody asked for is still said.
type Handler = { run: () => void };
export const handler: Handler = {
  run: () => {
    const n: number = "a";
    n.toFixed();
  },
  extra: 1,
};
export const named: Handler = {
  run: function () {
    const n: number = "a";
    n.toFixed();
  },
  extra: 1,
};

// What every object has need not be written.
export const shown: { toString(): string } = {};
declare function describe(value: { toString(): string; v: number }): void;
describe({ v: 1 });
describe({});
export const other: { toString(): number } = {};
