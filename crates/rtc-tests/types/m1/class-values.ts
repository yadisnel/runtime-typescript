class Point {
  static origin = "zero";
  constructor(readonly x: number) {}
  same() {
    return this;
  }
  twice() {
    return this.x * 2;
  }
}
function named(value: { origin: string }): string {
  return value.origin;
}
named(Point);
class Flat extends Point {}
named(Flat);
const wrongStatic: { origin: number } = Point;
const holds = Point.hasOwnProperty("x");
const shown: string = Point.name + Point.length;
const prototype: Point = Point.prototype;
let base = Point;
base = Flat;
abstract class Shape {
  static kind = "shape";
}
const abstractValue: abstract new () => Shape = Shape;
const concreteValue: new () => Shape = Shape;
class Hidden {
  private constructor() {}
  static make() {
    return new Hidden();
  }
}
class Guarded {
  protected constructor() {}
}
let guarded = Guarded;
let open = class {
  constructor() {}
};
open = Hidden;
const twice: string = new Point(1).twice();
const same: Flat = new Flat(1).same();
const C = class D {
  static #secret = 1;
  static self() {
    return D;
  }
  copy(): D {
    return new D();
  }
  static read(): number {
    return D.#secret;
  }
};
C.self().#secret;
const copied = new C().copy();
D.read();
const Nested = class extends class {
  a = 1;
} {
  b = 2;
};
const both = new Nested().a + new Nested().b;
const absent = new Nested().c;
interface Plain {
  m(): void;
}
class Methods {
  m() {}
}
declare const plain: Plain;
const kept = { ...plain }.m();
const lost = { ...new Methods() }.m();
interface Handler {
  on(value: Point): void;
  call: (value: Point) => void;
}
class Special implements Handler {
  on(value: Flat): void {
    console.log(value.x);
  }
  call = (value: Flat & { z: number }) => console.log(value.z);
}
export { wrongStatic, holds, shown, prototype, base, abstractValue, concreteValue, guarded, open, twice, same };
export { copied, both, absent, kept, lost, Special };
