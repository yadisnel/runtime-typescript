// What a function with a `this` parameter asks of the value before the dot, alone, in an object and in a union.
interface Real { method(this: this, n: number): void; data: string; }
interface Fake { method(this: this, n: number): void; data: number; }
export function test(r: Real | Fake, q: Real | undefined): void { r.method(12); q?.method(1); }
function area(this: { side: number }, k: number): number { return k; }
area(2);
const sq = { side: 2, area };
sq.area(3);
const bad = { side: "x", area };
bad.area(3);
const plain: { area(this: void): number } = { area() { return 1; } };
plain.area();
const free: (this: Real) => void = () => {};
free();
class K { v = 1; m(this: K): number { return this.v; } }
const k = new K();
k.m();
const o = { m: k.m };
o.m();
const fe = function (this: K, a: number): number { return a; };
fe(1);
function gen<T extends { id: string }>(this: T, x: T): void {}
const g = { id: "a", gen };
g.gen(g);
const w: (this: { a: string }) => void = area;
