// Who may read and write an accessor whose setter is less accessible, and the protected members a this parameter reaches.
class A {
  private v = 1;
  get a() { return this.v; }
  private set a(x: number) { this.v = x; }
  protected set b(x: number) { this.v = x; }
  get b() { return this.v; }
  static get s() { return 1; }
  protected static set s(x: number) { console.log(x); }
  f(o: A) { o.a = 1; o.b = 2; A.s = 3; }
}
class B extends A {
  g(o: A, p: B) { this.b = 1; p.b = 2; o.b = 3; p.a = 4; B.s = 5; A.s = 6; return p.a + o.b; }
}
declare const o: A;
o.a; o.b; A.s;
o.a = 1; o.b = 2; A.s = 3;
o.a++; o.b += 1; [o.a] = [1]; ({ x: o.b } = { x: 1 });
const { a, b } = o;
function h(this: B, p: B, q: A) { this.b = 1; p.b = 2; q.b = 3; p.a = 4; return a + b; }
function i<T extends B>(this: T, p: B) { this.b = 1; p.b = 2; const f = () => { p.b = 3; }; function j() { p.b = 4; } f(); j(); }
for (o.a of [1]) {}
class Host { m(this: A, a: A, h: Host) { this.b = 1; a.b = 2; h.n = 3; this.n; } protected set n(x: number) { console.log(x); } protected get n() { return 1; } }
