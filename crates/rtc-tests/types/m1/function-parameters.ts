// The functions of a type parameter are compared as any other type, and those written in a method as functions.
type Narrow = (x: string | number) => number;
type Wide = (x: string) => unknown;

interface Each<T> {
  each(call: (value: T) => void): void;
}
interface Has<T> {
  has(value: T): boolean;
}
interface Keeps<T> {
  keep: (value: T) => void;
}
interface HasNarrow {
  has(value: Narrow): boolean;
}
interface TakesNarrow {
  take(value: Narrow): boolean;
}
interface TakesWide {
  take(value: Wide): boolean;
}
interface HasWide {
  has(value: Wide): boolean;
}
interface EachNarrow {
  each(call: (value: Narrow) => void): void;
}
interface EachWide {
  each(call: (value: Wide) => void): void;
}

declare const each: Each<Narrow>;
declare const has: Has<Narrow>;
declare const keeps: Keeps<Narrow>;
declare const takesNarrow: TakesNarrow;
declare const eachNarrow: EachNarrow;
declare const set: Set<Narrow>;
declare const map: Map<string, Narrow>;
declare const wideSet: Set<Wide>;

export const a1: Each<Wide> = each;
export const a2: Has<Wide> = has;
export const a3: Keeps<Wide> = keeps;
export const a4: TakesWide = takesNarrow;
export const a5: EachWide = eachNarrow;
export const a6: Set<Wide> = set;
export const a7: ReadonlySet<Wide> = set;
export const a8: ReadonlyMap<string, Wide> = map;
export const a9: Iterable<Wide> = set;
export const b1: ReadonlySet<Narrow> = wideSet;
export const b2: Set<Narrow> = wideSet;
export const b3: HasNarrow = has;
export const b4: HasWide = has;

interface MayHave<T> {
  has(value: T | undefined): boolean;
}
interface Given<T> {
  has(value: (of: T) => void): boolean;
}
interface EachOf {
  each(call: (value: (inner: string | number) => void) => void): void;
}
interface EachOfWide {
  each(call: (value: (inner: string) => void) => void): void;
}
declare const mayHave: MayHave<Narrow>;
declare const given: Given<Narrow>;
declare const eachOf: EachOf;
declare const eachOfWide: EachOfWide;

export const c1: MayHave<Wide> = mayHave;
export const c2: Given<Wide> = given;
export const c3: EachOfWide = eachOf;
export const c4: EachOf = eachOfWide;

interface MayHaveWide {
  has(value: Wide | undefined): boolean;
}
interface GivenWide {
  has(value: (of: Wide) => void): boolean;
}
interface KeepsWide {
  keep: (value: Wide) => void;
}
interface Picks<T> {
  has(value: T extends string ? never : T): boolean;
}
interface EachWideToo {
  each(call: (value: Wide) => void): void;
}
declare const picks: Picks<Narrow>;

export const d1: MayHaveWide = mayHave;
export const d2: GivenWide = given;
export const d3: KeepsWide = keeps;
export const d4: HasWide = picks;
export const d5: EachWideToo = each;
