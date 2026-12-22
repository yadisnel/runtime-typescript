// Private accessors give each other the types they lack.
class A {
  get #a() { return 1; }
  set #a(x) { const y: null = x; console.log(y); }
  get #b() { return 1; }
  set #b(x: number | string) { console.log(x); }
  static get #c(): string { return ""; }
  static set #c(x) { x.length; x.foo; }
  set #d(x) { console.log(x); }
  f() { this.#a = "x"; this.#b = "x"; const n: null = this.#b; A.#c = 1; this.#d = 2; return n; }
}
new A().f();
