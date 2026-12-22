// @filename: enum.ts
export enum Enum {
  A,
  B,
}
export class Plain {}

// @filename: alias.ts
import { Enum, Plain } from "./enum";
import { Enum as Renamed } from "./enum";
import EnumA = Enum.A;
export type EnumA = [string];
import EnumB = Enum.B;
type EnumB = 1;
import EnumC = Enum.B;
const EnumC = 1;
export import EnumD = Enum.A;
import Whole = Enum;
import Missing = Enum.C;
import Lost = Nowhere.Inside;
import LostToo = Nowhere;
import Deep = Nowhere.A.B;
import type Typed = Enum.A;
import OfClass = Plain;
import OfMember = Plain.Inside;
const local = { a: 1 };
import OfValue = local.a;
export import Exported = Nowhere.Inside;
export type Renamed = 1;
const first: Whole = Whole.A;
const wrong: Whole = "a";
export { first, wrong };

// @filename: star.ts
export * as again from "./enum";
export * as all from "./enum";
export * from "./alias";

// @filename: one.ts
import type { A } from "./two";
export type { A as B };

// @filename: two.ts
import type { B } from "./one";
export type { B as A };

// @filename: three.ts
import { X as Y } from "./four";
export { Y as X };

// @filename: four.ts
export { X } from "./three";

// @filename: reader.ts
import { X } from "./four";
export const read = X;
