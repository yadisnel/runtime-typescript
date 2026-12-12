// @filename: first.ts
export class Foo {
  size = 1;
}
export enum Kind {
  A,
}
// @filename: second.ts
import { Foo } from "./first";
export class Bar extends Foo {
  label = "";
}
export enum Mode {
  B = 1,
}
// @filename: cycle.ts
interface Shape {
  size: number;
}
class Loop extends Shape {}
class One extends Two {}
class Two extends Three {}
class Three extends One {}
export { Loop, One, Two, Three };
// @filename: main.ts
import { Bar } from "./second";
import { Mode } from "./second";
const bar = new Bar();
const size: string = bar.size;
const mode: Mode = Mode.B;
export { size, mode };
