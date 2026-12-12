// @filename: a.ts
enum Kind {
  First,
}
class Shape {
  side = 1;
}
export type { Kind };
export type { Shape };
export const plain = 1;
// @filename: b.ts
export type { Kind } from "./a";
// @filename: cycle-one.ts
export type { Loop } from "./cycle-two";
// @filename: cycle-two.ts
export type { Loop } from "./cycle-one";
// @filename: main.ts
import type { Kind } from "./b";
import * as everything from "./a";
import type * as typesOnly from "./a";
const first = Kind.First;
const shape = everything.Shape;
const value = typesOnly.plain;
let kept: Kind;
export { first, shape, value, kept };
