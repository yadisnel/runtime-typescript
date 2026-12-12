// Comments before the argument of return and throw, in every form the printer checks for one.
function f(a, b, c, o, x, X, B) {
  if (a) return /* a */ x;
  if (b) return /* b */ f();
  if (c) return /* c */ (o).p;
  if (a) return /* d */ a + b;
  if (b) return /* e */ a ? b : c;
  if (c) return /* f */ a, b;
  if (a) return /* g */ a = b;
  if (b) return /* h */ [a] = b;
  if (c) return /* i */ ({ a } = b);
  if (a) return /* j */ a?.b;
  if (b) return /* k */ a?.();
  if (c) return /* l */ import("x");
  if (a) return /* m */ x++;
  if (b) return /* n */ new X();
  if (c) return /* o */ `t${a}`;
  if (a) return /* p */ a.b.c();
  if (b) return /* q */ o.p = 1;
  if (c) return /* r */ o[x] = 1;
  if (a) return /* s */ (a)?.b.c;
  if (b) return (
    // t
    a
  );
  if (c) throw /* u */ new Error();
  throw /* v */ a + b;
}
class C extends Object {
  m() {
    if (this) return /* w */ super.m();
    return /* x */ super.x;
  }
}
