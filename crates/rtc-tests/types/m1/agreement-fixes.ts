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
function run(fn: (...args: [number, string]) => void): void {
  fn(1, "a");
}
run((count, name) => {
  const wrongCount: string = count;
  const wrongName: number = name;
});
function spread(fn: (first: boolean, ...rest: number[]) => void): void {
  fn(true, 1);
}
spread((flag, value) => {
  const wrongFlag: string = flag;
  const wrongValue: string = value;
});
function wrap<Args extends unknown[]>(fn: (...args: Args) => void): void {
  return fn === undefined ? undefined : undefined;
}
wrap(({ cancelable } = {}) => {});
class WithMethods {
  field = 12;
  method(): void {}
  get reading(): number {
    return 0;
  }
}
class MoreMethods extends WithMethods {
  extra(): void {}
}
const copied = { ...new MoreMethods() };
const copiedField: number = copied.field;
copied.method();
const copiedReading: number = copied.reading;
copied.extra();
export { copiedField, copiedReading };
export { box, fixedText, looseText, looseName, looseByName, joined, Holder, Derived, element, first };
