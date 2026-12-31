const a: string = one();
function one() { return 1; }
class A {
  first() { const n: string = this.second(); return this.second(); }
  second() { return 2; }
  static make() { return new A(); }
  held = this.second();
  get got() { return this.second(); }
}
const b: string = new A().first();
function early(x: A) { const w: string = x.second(); const v: string = x.held; const u: string = x.got; }
const d = new (class { m() { return 1; } n() { return this.m(); } })();
const e: string = d.m();
export { a, b, e };
