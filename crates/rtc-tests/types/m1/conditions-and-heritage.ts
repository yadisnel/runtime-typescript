// @filename: shapes.ts
export interface Shape {
  area(): number;
}
// @filename: main.ts
import * as Shapes from "./shapes";
declare const count: number | undefined;
declare const label: string | null;
declare function ready(): boolean;
if (-count) {
  const negated: number | undefined = count;
}
if (undefined === count) {
  const none: undefined = count;
}
if (count === undefined) {
  const alsoNone: undefined = count;
}
if (label !== null) {
  const text: string = label;
}
if (label === "x") {
  const exact: "x" = label;
}
declare const unknownValue: unknown;
if (typeof unknownValue === "object") {
  const objectOrNull: object | null = unknownValue;
}
if (ready() && count) {
  const set: number = count;
}
const pair: readonly [number, number] = [1, 2];
const list: number[] = pair;
type Pair<T> = { first: T; second: T };
type Other<T> = { first: T; second: T };
declare const numbers: Pair<number>;
const otherNumbers: Other<string> = numbers;
class Secret {
  private hidden = 1;
}
class Exposed {
  hidden = 1;
}
const exposed: Exposed = new Secret();
const secret: Secret = new Exposed();
type Optional = { a?: number };
type Required = { a: number };
declare const maybeA: Optional;
const definitelyA: Required = maybeA;
interface FromString extends String {}
type Callback = (value: number) => void;
interface Callable extends Callback {
  extra: number;
}
class Square implements Shapes.Shape {
  area(): string {
    return "big";
  }
}
class Base<T> {
  value!: T;
  static make(): number {
    return 1;
  }
}
class Child extends Base<string> {
  value!: number;
  static make(): string {
    return "x";
  }
}
abstract class Abstract {
  abstract shape: string;
}
class Concrete extends Abstract {
  shape!: string;
}
type ValueOf<T> = T[keyof T];
const valueOf: ValueOf<{ a: number; b: string }> = true;
type Mapped<K extends string> = { [P in K]: number };
const mapped: Mapped<"x" | "y"> = { x: 1 };
export { Concrete };
export { list, otherNumbers, exposed, secret, definitelyA, Square, Child, valueOf, mapped };
export type { FromString, Callable };
