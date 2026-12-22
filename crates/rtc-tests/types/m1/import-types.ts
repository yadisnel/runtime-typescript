// @filename: shapes.ts
export interface Box<T> {
  value: T;
}
export const size = 1;
export class Base {
  width = 1;
}
export enum Size {
  Small = "small",
  Large = "large",
}
export type Self = typeof import("./cycle");
// @filename: cycle.ts
export type Back = typeof import("./shapes");
export const depth: number = 1;
// @filename: index.ts
export * as shapes from "./shapes";
// @filename: main.ts
type Loaded = typeof import("./shapes");
declare const loaded: Loaded;
const wrong: string = loaded.size;
const base: string = new loaded.Base().width;
let nested: import("./shapes").Box<import("./shapes").Box<number>>;
nested = { value: { value: "a" } };
function guard(value: unknown): value is import("./shapes").Box<string> {
  return typeof value === "object";
}
declare const some: unknown;
if (guard(some)) {
  const n: number = some.value;
  console.log(n);
}
type Named = `a-${keyof import("./shapes").Box<string>}`;
const named: Named = "a-other";
type Inner<T> = T extends import("./shapes").Box<infer U extends string> ? U : never;
const inner: Inner<import("./shapes").Box<"x">> = "y";
type Missing = typeof import("./nothing");
function limited<T extends import("./shapes").Box<number>>(value: T): string {
  return value.value;
}
const small: import("./shapes").Size.Small = "large";
const viaObject: import("./index").shapes.Box<string> = { value: 1 };
const viaEnum: import("./index").shapes.Size.Large = 2;
type NoMember = import("./shapes").Size.Medium;
type NoType = import("./index").shapes.Nothing;
const width: typeof import("./shapes").size = "x";
const deep: typeof import("./index").shapes.size = "x";
declare const cycle: import("./shapes").Self;
const depth: string = cycle.depth;
declare const back: import("./cycle").Back;
const size: string = back.size;
function bounded<T extends import("./shapes").Unknown>(value: T): T {
  return value;
}
interface Holder<T> {
  value: unknown;
  other?: T;
}
class Made<T = import("./shapes").Unknown> implements Holder<import("./shapes").Unknown2> {
  value!: T;
}
export { wrong, base, nested, named, inner, limited, small, viaObject, viaEnum, width, deep, depth, size, bounded };
export type { Missing, NoMember, NoType, Made };
