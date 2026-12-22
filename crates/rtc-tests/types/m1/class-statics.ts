class A { o = { a: 1 }; static s = { b: 2 }; f = (x: number) => x; readonly r = { c: "a" as const }; }
const a = new A();
a.o.b;
A.s.c;
a.f("x");
const r: "b" = a.r.c;
interface HasS { s: { b: number }; }
const h: HasS = A;
interface HasT { s: { b: string }; }
const h2: HasT = A;
interface Ctor { new (): { o: { a: string } }; }
const c1: Ctor = A;
interface Ctor2 { new (x: number): A; missing: string; }
const c2: Ctor2 = A;
abstract class Ab { static q = 1; }
const c3: new () => Ab = Ab;
const c4: abstract new () => Ab = Ab;
class P { private constructor() {} }
const c5: new () => P = P;
class G<T> { v: T | null = null; constructor(x: T) {} static of = 1; }
const c6: new (x: string) => G<string> = G;
const c7: new (x: string) => G<number> = G;
const c8: { of: string } = G;
class D extends A { constructor(q: string) { super(); } }
const c9: new () => A = D;
const c11: object = A;
const c13: { prototype: A; name: string } = A;
const c14: typeof A = D;
const c15: typeof A = class { o = { a: 1 }; f = (x: number) => x; r = { c: "a" as const }; static s = { b: 1 }; };
export {};
