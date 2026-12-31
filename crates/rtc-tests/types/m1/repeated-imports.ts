// @filename: a.ts
export const a = 1;
export type T = 1;
export interface I {
  a: 1;
}
// @filename: main.ts
import { a as b, a as b } from "./a";
import { a } from "./a";
import { a } from "./a";
import type { T } from "./a";
import type { T } from "./a";
import type { I as Z } from "./a";
import type { I } from "./a";
const c: I = { a: 1 };
