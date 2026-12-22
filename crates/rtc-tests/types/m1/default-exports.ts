// @filename: a.ts
export default interface Shape<T> {
  side: T;
}
// @filename: b.ts
export default class Box {
  size = 1;
}
export const one = 1;
export const two = 2;
// @filename: c.ts
export const one = "1";
export const three = 3;
// @filename: d.ts
export * from "./b";
export * from "./c";
export * as inner from "./c";
// @filename: e.ts
import type Shape from "./a";
import Box, { one } from "./b";
import * as d from "./d";
import { inner } from "./d";
import none from "./c";
const shape: Shape<number> = { side: "x" };
const bare: Shape = { side: 1 };
const box: Box = new Box();
console.log(shape, bare, box.size, box.sized, one, d.two, d.missing, d.inner.three, inner.three, inner.four, none);
