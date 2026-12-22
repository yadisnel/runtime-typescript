// The `this` parameter of a function: no argument, and the type its receiver must have at each call.
interface Counted {
  n: number;
}
type Reader = (this: Counted, by: number) => number;
const read: Reader = function (this: Counted, by: number): number {
  return by;
};
const holder: { n: number; read: Reader; maybe?: Reader } = { n: 2, read };
export const two: number = holder.read(1);
holder.maybe = read;
export const three: number = holder!.maybe!(3);
export const four: number = holder.maybe(2);
export const few: number = holder.read();
export const many: number = holder.read(1, 2);
export const loose: number = read(1);
const other = { m: 1, read };
export const wrong: number = other.read(1);

interface Named {
  name: string;
  greet(this: Named, to: string): string;
}
const named: Named = { name: "a", greet: (to: string) => to };
export const greeting: string = named.greet("b");
const greet = named.greet;
export const lost: string = greet("b");

declare function itself<T>(this: T): T;
export const same: number = { n: 1, itself }.itself().n;

// Two types relate by their receivers as by a parameter.
type Wide = (this: { n: number }) => void;
type Narrow = (this: { n: number; m: number }) => void;
declare const wide: Wide;
declare const narrow: Narrow;
export const fits: Narrow = wide;
export const breaks: Wide = narrow;
export const free: () => void = narrow;

export function shown(value: Reader): string {
  return value;
}

// A condition kept in a constant tells about a read-only property of the class.
export class Held {
  constructor(
    readonly x: string | number,
    public y: string | number,
  ) {}
  text(): string {
    const isText = typeof this.x === "string";
    return isText ? this.x : "";
  }
  open(): string {
    const isText = typeof this.y === "string";
    return isText ? this.y : "";
  }
}
