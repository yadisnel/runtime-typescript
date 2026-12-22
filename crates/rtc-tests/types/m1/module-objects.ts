// @filename: shapes.ts
// The types of a module are read through its object, `import * as`, by the declarations of the module that imports it,
// also one level down and through an alias.
export class Shape {
  side = 1;
}
export interface Box<T> {
  value: T;
}
export const unit = 1;
// @filename: library.ts
import * as shapes from "./shapes";
export { shapes };
// @filename: use.ts
import * as library from "./library";
import * as own from "./shapes";
import shapes = library.shapes;
import Shape = library.shapes.Shape;
import Box = library.shapes.Box;
import Again = shapes.Shape;
export type Named = own.Shape;
export type Aliased = shapes.Shape;
export type Nested = library.shapes.Shape;
export interface Holder {
  shape: own.Shape;
}
export const named: Named = { side: "a" };
export const aliased: Aliased = { side: "a" };
export const nested: Nested = { side: "a" };
export const direct: Shape = { side: "a" };
export const again: Again = { side: "a" };
export const holder: Holder = { shape: { side: "a" } };
export const side: string = new Shape().side;
export const box: Box<number> = { value: "a" };
export const boxed: library.shapes.Box<number> = { value: "a" };
export type Missing = library.shapes.Missing;
export type Also = own.Missing;
export type Value = own.unit;
export type OfClass = Shape.Inner;
export type OfValue = side.Inner;
export interface FromValue extends own.unit {}
// @filename: first.ts
import * as second from "./second";
export type Pair = { other: second.Other };
export const pair: Pair = { other: { name: "a" } };
// @filename: second.ts
import * as first from "./first";
export type Other = { name: string };
export const name: first.Pair = { other: { name: 1 } };
