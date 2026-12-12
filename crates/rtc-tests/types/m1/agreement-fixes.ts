const box = {
  get size(): number {
    return 1;
  },
  set size(value) {
    const checked: string = value;
  },
};
const enum Fixed {
  A,
}
enum Loose {
  A,
  B,
}
const fixedText = Fixed.toString;
const looseText = Loose.toString();
const looseName = Loose["C"];
const looseByName = Loose["A"];
function equal<T>(a: T, b: T): T {
  return a ?? b;
}
type Shape = { foo: string };
type Detail = { foo: string; bar: number };
declare const shape: Shape;
declare const maybeDetail: Detail | undefined;
const joined: number = equal(shape, maybeDetail);
const key = "slot";
class Holder {
  #secret = 1;
  [key]: string;
  constructor() {
    this[key] = "set";
  }
  peek(other: Holder): number {
    return other.#secret;
  }
}
class Base {
  name(): string {
    return "base";
  }
}
class Derived extends Base {
  make(): number {
    class Inner {
      [super.name()](): number {
        return 1;
      }
    }
    return new Inner() === undefined ? 0 : 1;
  }
}
type ElementOf<T> = T extends Array<infer E> ? E : never;
const element: ElementOf<string[]> = 1;
type First<T> = T extends [infer F, ...unknown[]] ? F : never;
const first: First<[boolean, number]> = "no";
export { box, fixedText, looseText, looseName, looseByName, joined, Holder, Derived, element, first };
