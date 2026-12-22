// The keys an object literal writes twice, and what a spread leaves of the ones before it.

const a = { get x() { return 1; }, x: 2, get x() { return 3; } };
const b = { x: 2, set x(v: number) {}, get x() { return 1; } };
const c = { get x() { return 1; }, set x(v: number) {}, x() {} };
const d = { get ["x"]() { return 1; }, x: 1 };
const e = { get [1]() { return 1; }, 1: 1 };
const x = 1;
const f = { get x() { return 1; }, x };
const g = { set x(v: number) {}, set x(v: number) {} };
const h = { x() {}, x() {} };
const i = { get x() { return 1; }, set x(v: number) {}, get x() { return 1; }, set x(v: number) {} };
const j = { x: 1, x: 2, get x() { return 1; }, x: 4 };
const l = { x() {}, x: 1 };
const m = { x: 1, x() {} };
const n = { x: 1, get x() { return 1; }, x() {} };
const o = { x() {}, get x() { return 1; }, x() {}, get x() { return 1; } };
const p = { [`x`]() {}, x() {} };
const k = { get x() { return 1; }, set x(v: number) {}, y: 1 };

interface Part {
  a?: number;
  b?: string;
}
function spreads(part: Part): void {
  const one = { a: 1, ...part };
  const n: number = one.a;
  const s: string = one.b;
  const two = { a: "x", ...part };
  const t: boolean = two.a;
  const three = { get a() { return 1; }, ...part };
  three.a = 2;
  const four = { ...part, ...part };
  const m: boolean = four;
  const five = { ...part, a: "y" };
  const y: number = five.a;
  void [n, s, t, m, y];
}

export { a, b, c, d, e, f, g, h, i, j, k, l, m, n, o, p, spreads };
