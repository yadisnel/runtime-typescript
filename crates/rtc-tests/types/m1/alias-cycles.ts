// @filename: first.ts
// Aliases that cross modules: a type alias made of itself through another module, and an import alias of something
// `import type` brought.
import type { Second } from "./second";
export type First = Second;
export type Fine = { next: Second };
// @filename: second.ts
import type { First, Fine } from "./first";
export type Second = First;
export type Uses = Fine | string;
// @filename: shapes.ts
export class Shape {
  side = 1;
}
export namespace nested {
  export const inner = 1;
}
// @filename: types.ts
import type * as shapes from "./shapes";
import type { nested } from "./shapes";
import * as real from "./shapes";
import Whole = shapes.Shape;
import Part = nested.inner;
import Good = real.Shape;
export { shapes };
export const good = new Good();
// @filename: through.ts
import * as types from "./types";
import Deep = types.shapes.Shape;
import Shallow = types.shapes;
export type Named = Shallow.Shape;
