function self(n: number) { return n > 0 ? self(n - 1) : 0; }
function quiet(n: number) { if (n > 0) { quiet(n - 1); } return 1; }
function kept(n: number) { const x = kept(n - 1); return 1; }
function carried(n: number) { const x = carried(n - 1); return x; }
function ping(n: number) { return pong(n); }
function pong(n: number) { return ping(n); }
function outer() { inner(); return 1; }
function inner() { return outer(); }
const i: string = inner();
function named() { return named; }
class C {
  a() { return this.b(); }
  b() { return this.a(); }
  get g() { return this.h; }
  get h() { return this.g; }
  x = this.m();
  m() { return this.x; }
  loop(n: number) { if (n) { this.loop(n - 1); } return "s"; }
  #p() { return 1; }
  readP() { const s: string = this.#p(); return this.#q(); }
  #q() { return 2; }
  static s() { return C.t(); }
  static t() { return 3; }
}
const k: number = new C().loop(1);
const q: string = new C().readP();
const t: string = C.s();
const arrow = () => arrow();
const one = () => two();
const two = () => one();
export { i, k, q, t, one, two, arrow, self, quiet, kept, carried, ping, named };
