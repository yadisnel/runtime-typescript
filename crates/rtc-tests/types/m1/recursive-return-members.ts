function deep() { return { v: 1, get: () => deep().v }; }
const a: string = deep().get();
function g1() { const h = () => g2(); return { v: h() }; }
function g2() { return g1(); }
function ok1() { return () => ok2(); }
function ok2() { return ok1(); }
const b: string = ok2()()();
function id<T>(x: T) { return { x, again: () => id(x) }; }
const c: string = id(1).again().again().x;
class Box<T> { constructor(readonly v: T) {} chain() { return { v: this.v, next: () => this.chain() }; } get self() { return { v: this.v, me: () => this.self }; } }
const d: string = new Box(1).chain().next().next().v;
const e: string = new Box(1).self.me().v;
const lit = new (class { m() { return () => this.m(); } n = 1; })();
const f: string = lit.m()()();
class F { next = () => this.next; }
async function as1() { return { n: 1, more: () => as1() }; }
as1().then((r) => { const x: string = r.n; return x; });
class P { #p() { return () => this.#p(); } go() { return this.#p()(); } }
const g: string = new P().go();
function outer<T>(t: T) { function inner() { return { t, r: () => inner() }; } return inner(); }
const h: string = outer(2).r().r().t;
export { a, b, c, d, e, f, g, h, g1, F };
