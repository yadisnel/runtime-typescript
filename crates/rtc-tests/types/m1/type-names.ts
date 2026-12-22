// @filename: names.ts
export const size = 1;
export enum Side {
  Left,
}
export interface Shape {
  area: number;
}

// @filename: main.ts
import * as names from "./names";
import { Side, type Shape } from "./names";

type Keyed = { [names.size]: string; [Side.Left]: number };
let early: typeof missing;
function typed(first: number, second: typeof first, third: typeof later): typeof first {
  let held: typeof inner;
  {
    const inner = 1;
    let same: typeof inner = inner;
    same;
  }
  const arrow = (value: number): typeof value => value;
  const named = function own(depth: number): number {
    const again: typeof own = own;
    return depth > 0 ? again(depth - 1) : 0;
  };
  for (const item of [1, 2]) {
    const copy: typeof item = item;
    copy;
  }
  for (let i = 0; i < 2; i++) {
    const at: typeof i = i;
    at;
  }
  try {
    named(1);
  } catch (error) {
    const caught: typeof error = error;
    caught;
  }
  switch (first) {
    case 1:
      const chosen = "a";
      let other: typeof chosen = chosen;
      other;
  }
  return arrow(first) + second;
}

type Call = (p: number, ...rest: string[]) => typeof p;
type Lost = (p: number) => typeof gone;
type Built = new (p: number) => typeof p;
type Is = (value: unknown) => value is Absent;
interface Members<T> {
  method<U extends T>(p: U): typeof p;
  field: typeof p;
  (call: number): typeof call;
}

type Bounded<T> = T extends infer A extends Nowhere ? A : A;
type Sibling<T> = T extends { a: infer U; b: infer V extends U } ? [U, V] : never;
type Twice<T> = T extends { a: infer U extends string; b: infer U extends number } ? U : never;
type Once<T> = T extends { a: infer U extends string; b: infer U } ? U : never;
type Same<T> = T extends { a: infer U extends string; b: infer U extends string } ? U : never;
type Text<T> = T extends `a${infer R}` ? R : never;
type Mapped<T> = { [K in keyof T as K extends Zed ? K : never]: Wat };

const val = 1;
type Value = val;
type InBranch<T> = T extends val ? 1 : 2;
let asValue: typeof Call;
let keyword: typeof string;
let library: typeof Partial;
let whole: typeof globalThis;
Shape;

class Holder<T> implements Unheard {
  constructor(first: number, public second: typeof first, third: string = "") {
    const own = third;
    let copy: typeof own = own;
    copy;
  }
}
const Made = class Inner {
  self: typeof Inner | undefined = undefined;
};
Made;

type Default<T extends Nope1 = Nope2> = T;
function generic<T extends Nope3>(value: T): T {
  return value;
}

type Keys = "x" | "y";
type One = "x";
type Meant = { [Keys]: number };
type K = number | string;
type MeantK = { [K]: number };
type Not = { [One]: number };
type Two = { [Keys]: number; b: 1 };
type Method = { [Keys](): number };
type Unknown = { [Nope.A]: number };
type Nested = { x?: { [Shape.a]: 0 } };
interface Computed {
  [One]: 1;
}

export default interface Exported<T> extends Unheard2 {
  value: T;
}
