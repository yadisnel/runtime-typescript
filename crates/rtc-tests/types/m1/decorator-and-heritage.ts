// @filename: shapes.ts
export interface Shape<T> {
  area(): T;
}
export const factory = {
  make(): typeof Base {
    return Base;
  },
};
export class Base {
  size = 1;
}
// @filename: main.ts
import * as shapes from "./shapes";
function logged(value: unknown, context: ClassGetterDecoratorContext): void {}
function fieldNumber(value: undefined, context: ClassFieldDecoratorContext): (initial: number) => number {
  return (initial) => initial;
}
function fieldVoid(value: undefined, context: ClassFieldDecoratorContext): void {}
function fieldText(value: undefined, context: ClassFieldDecoratorContext): string {
  return "x";
}
class Decorated {
  @logged get reading(): number {
    return 1;
  }
  @fieldNumber first: number = 1;
  @fieldVoid second: number = 2;
  @fieldText third: number = 3;
  @missingDecorator fourth: number = 4;
}
type Callback = () => void;
interface Callable extends Callback {
  (): number;
}
type Text = string;
interface FromText extends Text {}
class Square implements shapes.Shape<number> {
  area(): string {
    return "big";
  }
}
class Made extends shapes.factory.make() {
  size = "large";
}
const settings = { run(): number { return 1; }, ["a" + "b"]: 1 } as const;
declare const definitely: number;
const nonNull: string = definitely!;
missingTotal += 1;
class Items {
  items = [];
  values = [1, "two"];
}
const items: string = new Items().items;
export { Decorated, Square, Made, settings, nonNull, items };
export type { Callable, FromText };
