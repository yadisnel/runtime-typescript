// @filename: a.ts
export class Shape {
  size = 1;
}
export const ratio = 2;
// @filename: b.ts
export type * from "./a";
// @filename: c.ts
export type * as shapes from "./a";
// @filename: d.ts
export type { ratio } from "./a";
// @filename: e.ts
import type { Shape } from "./a";
export { Shape };
// @filename: main.ts
import { Shape } from "./b";
import { shapes } from "./c";
import { ratio } from "./d";
import { Shape as Again } from "./e";
const made = new Shape();
const viaNamespace = new shapes.Shape();
const read = ratio;
const again = new Again();
const typed: Shape = { size: 2 };
export { made, viaNamespace, read, again, typed };
