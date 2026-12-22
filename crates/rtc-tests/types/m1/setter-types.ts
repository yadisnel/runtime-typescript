// Accessors whose setter takes another type than their getter gives, in a class, an interface, a type and a literal.
class A {
  private v = "";
  get a(): string { return this.v; }
  set a(x: string | number) { this.v = String(x); }
  static get s(): number { return 1; }
  static set s(x: number | undefined) { console.log(x); }
  get #p(): string { return ""; }
  set #p(x: number) { console.log(x); }
  f() { this.#p = 1; this.#p = "a"; this.a = 1; this.a += 1; this.a = true; const n: null = this.a; const m: null = this.#p; return [n, m]; }
}
class B extends A { g() { this.a = 2; B.s = undefined; B.s = ""; } }
declare const o: A;
o.a = 1; const z: null = o.a; o.a = "x"; const y: null = o.a; o.a = true;
o.a += 1; o.a ||= 1; o.a ??= true;
[o.a] = [1]; [o.a] = [true]; ({ q: o.a } = { q: 2 });
A.s = undefined; const k: null = A.s; A.s++;
for (o.a of [1, true]) {}
interface I { get a(): string; set a(x: string | number); }
declare const i: I;
i.a = 1; i.a = true; const w: null = i.a;
type T = { get a(): string; set a(x: number) };
declare const t: T;
t.a = 1; t.a = "x"; const v: null = t.a;
const lit = { get a() { return 1; }, set a(x: number | string) { console.log(x); } };
lit.a = "x"; lit.a = true; const u: null = lit.a;
const p1: { a: string } = o; const p2: { a: number } = t; const p3: { a: string } = t;
class C { get a(): string { return ""; } set a(x) { const r: null = x; console.log(r); } }
new C().a = 1;
class D { get a() { return 1; } set a(x: string) { console.log(x); } }
new D().a = 1; new D().a = "";
class G<X> { constructor(private x: X) {} get a(): X { return this.x; } set a(x: X | undefined) { console.log(x); } }
const g = new G(1); g.a = undefined; g.a = ""; const h: null = g.a;
class H<S> { get a(): string { return ""; } set a(x: string | ((item: S) => string)) { console.log(x); } }
const h1 = new H<{ p: string }>(); h1.a = (item) => item.p; h1["a"] = (item) => item.p; h1["a"] = (item) => item.q; h1["a"] = 1;
