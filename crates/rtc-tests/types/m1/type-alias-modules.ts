// @filename: a.ts
import type { B } from "./b";
import type { Fine } from "./b";
export type A = B;
export type Own = (Fine);
export class Real {}
// @filename: b.ts
import type { A } from "./a";
import type { Third } from "./c";
export type B = A;
export type Fine = number;
export type C = (Third);
// @filename: c.ts
import type { C } from "./b";
import type * as a from "./a";
import * as b from "./d";
import Real = a.Real;
import Inner = b.a.Real;
import Listed = b.Only;
export type Third = C;
console.log(Real, Inner, Listed);
// @filename: d.ts
import type * as a from "./a";
class Only {}
export { a };
export type { Only };
