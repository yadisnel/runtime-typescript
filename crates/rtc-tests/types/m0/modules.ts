// @filename: shapes.ts
export interface Point { x: number; y: number }
export const origin: Point = { x: 0, y: 0 };
export function dist(p: Point): number {
  return p.x + p.y;
}
export default 42;
// @filename: main.ts
import answer, { origin, dist, type Point, missing } from "./shapes";
import { nothing } from "./absent";
import * as shapes from "./shapes";
const p: Point = { x: 1, y: "2" };
const d: string = dist(origin);
const a: string = answer;
const o: number = shapes.origin;
export { p, d, a, o, nothing, missing };
