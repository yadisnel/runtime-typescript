// @filename: source.ts
export enum Kind {
  First,
}
export const value = 1;
export interface Shape {
  size: number;
}
export type Alias = string;
export const other = 2;
export const third = 3;
// @filename: main.ts
import { Kind, value, Shape, Alias } from "./source";
import type { other } from "./source";
import * as third from "./source";
type Kind = number;
interface value {
  size: number;
}
const Shape = 1;
type Alias = number;
const other = 4;
const third = 5;
export { Kind, value, Shape, Alias, other, third };
