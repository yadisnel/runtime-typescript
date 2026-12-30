// `Object.prototype.toString.call` says what a value is, also of one with a `toString` of its own.
import { style } from "rt:cli";

class Box {
  toString(): string {
    return "a box";
  }
  get [Symbol.toStringTag](): string {
    return "Box";
  }
}

class Plain {
  readonly size = 1;
}

class Failure extends TypeError {}

function tag(value: unknown): string {
  return Object.prototype.toString.call(value).slice(8, -1);
}

function either(value: string | number[] | undefined | Date): string {
  return Object.prototype.toString.call(value);
}

export function run(): string {
  const all: unknown[] = [
    1, "a", true, 2n, Symbol.iterator, null, undefined, [1], [1, "a"], () => 1, {}, new Plain(), new Box(), new Date(0),
    /a/, new Error("e"), new Failure("f"), new Map<string, number>(), new Set<string>(), Promise.resolve(1),
  ];
  const parts = [either("a"), either([1]), either(undefined), either(new Date(0))];
  const own = Object.prototype.toString.call(new Box()) + String(new Box()) + Object.prototype.toString.call([]);
  return `${all.map(tag).join(" ")};${parts.join(" ")};${own};${typeof style}`;
}
