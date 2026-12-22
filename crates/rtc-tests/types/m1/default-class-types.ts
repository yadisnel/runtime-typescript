// @filename: named.ts
// A class exported by default gives the module that imports it the type of its instances, with a name or without one.
export default class Named {
  side = 1;
}
// @filename: unnamed.ts
export default class {
  side = 1;
}
// @filename: generic.ts
export default class<T> {
  value!: T;
}
// @filename: held.ts
export default interface Held<T> {
  value: T;
}
// @filename: objects.ts
export * as shapes from "./named";
// @filename: hidden.ts
import type Named from "./named";
export { Named };
// @filename: passed.ts
import * as hidden from "./hidden";
export { hidden as default };
// @filename: use.ts
import Named from "./named";
import type Unnamed from "./unnamed";
import { default as Again } from "./named";
import Generic from "./generic";
import Held from "./held";
import { shapes } from "./objects";
import passed from "./passed";
export const named: Named = { side: "a" };
export const unnamed: Unnamed = { side: "a" };
export const again: Again = { side: "a" };
export const generic: Generic<number> = { value: "a" };
export const held: Held<number> = { value: "a" };
export const through: shapes.default = { side: "a" };
export const kept: passed.Named = {};
export const made = new passed.Named();
