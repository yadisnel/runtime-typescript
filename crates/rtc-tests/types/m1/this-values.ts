// A value of type `this` goes where `this` is asked for: itself, its members and what its methods return.
class A {
  next?: this;
  all(): this[] { return []; }
  me(): this { return this; }
  a(): this[] { return [this]; }
  b(): this[] { return this.all(); }
  c(): this { return this.me(); }
  d(): this | undefined { return this.next; }
  e(): this[] { return this.next === undefined ? [] : this.next.all(); }
  f(): this[] { return [...this.all()]; }
  g(): this[] { return this.next === undefined ? [this] : [this.next.me()]; }
}
class B<T> {
  constructor(readonly item: T) {}
  p(f: (b: this) => T): T { return f(this); }
  q(f: (b: this) => void): void { f(this); }
}
class C {
  p(f: (b: this) => void): void { f(this); }
  r(b: this): void { this.r(this); b.r(this); }
}
export { A, B, C };
