// @filename: shapes.ts
export default class Shape {}
export class Circle {}
// @filename: area.ts
export default function area(r: number): number {
  return r * r;
}
// @filename: main.ts
import Shape from "./shapes";
import area from "./area";
import { Circle } from "./shapes";
function later(): Square {
  return new Square();
}
const early = new Square();
class Square {}
const shape = new Shape();
const circle = new Circle();
const wrong: string = area(2);
export { later, early, shape, circle, wrong };
