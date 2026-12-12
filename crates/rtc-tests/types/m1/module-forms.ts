// @filename: shapes.ts
export const side = 2;
export const area = 4;
export default interface Shape {
  sides: number;
}
// @filename: all.ts
export * from "./shapes";
export const extra = true;
// @filename: plain.ts
export const only = 1;
// @filename: main.ts
import type Shape from "./shapes";
import { side, area, extra, missingName } from "./all";
import Nothing from "./plain";
import { "only" as renamed } from "./plain";
const square: Shape = { sides: "four" };
const sum: string = side + area;
const flag: number = extra;
export { square, sum, flag, Nothing, renamed, missingName };
