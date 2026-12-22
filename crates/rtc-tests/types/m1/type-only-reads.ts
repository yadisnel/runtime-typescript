// @filename: shapes.ts
export interface Shape {
  area: 1;
}
export type Alias = 1;
export class Round {}
enum Side {
  Left,
}
export type { Side };

// @filename: main.ts
import type { Shape } from "./shapes";
import { type Alias } from "./shapes";
import { type Round } from "./shapes";
import { Side } from "./shapes";
Shape;
Alias;
Round;
Side;
const shape: Shape = { area: 1 };
const alias: Alias = 1;
let round: Round;
let side: Side;
export { shape, alias, round, side };
