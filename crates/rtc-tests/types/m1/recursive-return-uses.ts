const o = { get g() { return () => this.g; }, n: 1 };
const a: string = o.g()();
function gen(n: number) { return { n, up: (k: number) => gen(n + k), all: [n] }; }
let c = gen(1); for (let i = 0; i < 3; i++) { c = c.up(i); }
const b: string = c.n;
function mutualA() { return { b: () => mutualB(), t: "a" }; }
function mutualB() { return { a: () => mutualA(), t: 1 }; }
const d: number = mutualA().b().a().t;
const e: string = mutualA().b().t;
function cond(n: number) { return n > 0 ? () => cond(n - 1) : undefined; }
const f: string = cond(3)?.();
function arr() { return [() => arr()]; }
const g: string = arr()[0]?.()[0];
export { a, b, d, e, f, g };
