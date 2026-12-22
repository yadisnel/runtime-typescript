// `this` in the members of an intersection, of a generic interface and of a type parameter's constraint.
interface Thing1 { a: number; self(): this; }
interface Thing2 { b: number; me(): this; }
interface Held<T> { held: T; again(): this; }
type Both = Thing1 & Thing2;
type With<T> = Held<T> & Thing1;
function f1(t: Both) {
  t = t.self();
  t = t.me().self().me();
  const a: string = t.me().self().a;
  return a;
}
function f2(t: With<number>) {
  t = t.again().self();
  const held: string = t.self().again().held;
  return held;
}
function f3<T extends Held<number>>(t: T): T {
  t = t.again();
  const held: string = t.again().held;
  return held === "" ? t : t.again();
}
export { f1, f2, f3 };
class Deferred {
  held = async (): Promise<this> => this;
  async itself(): Promise<this> {
    return this;
  }
  async again(): Promise<this> {
    await this.itself();
    return this.itself();
  }
}
abstract class Source<T> {
  abstract next(): T;
  abstract of(value: T): Source<T>;
}
class Numbers extends Source<number> {
  next(): number {
    return 1;
  }
  of(value: string): Source<number> {
    return value === "" ? this : new Numbers();
  }
}
class Outer {
  self() {
    return this;
  }
}
function inner<T extends Outer>(x: T) {
  function deeper<U extends T>(y: U) {
    y = y.self();
    return y;
  }
  x = x.self();
  return deeper(x);
}
export { Deferred, Numbers, inner };
