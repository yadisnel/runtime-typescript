type Chosen<K> = K extends string ? Chosen<K> : 1;
type Grown<K> = K | Grown<K[]>;
type Table = Record<string, Table>;
type Loose = Partial<Loose>;
type Later = Promise<Later>;
type Nested = Nested[] | Map<string, Nested>;
type Back = { a: Back["a"] };
interface Pair {
  left: Side;
}
type Side = Pair["left"];
type Wrapped<K, N extends string> = K | { [P in N]: Wrapped<K, N> }[N];
type Closed = Wrapped<number, "M">;
interface Bag<K> {
  held: K;
}
type Inner = Bag<Inner["held"]>;
type Sized = [Sized["length"]];
type Picked = [1][Picked];
type Counted = Bag<Counted extends { held: number } ? number : number>;

type Same<K extends K> = 1;
type Crossed<K extends V, V extends K> = 1;
type Held<K extends { a: K }> = 1;
type Joined<K extends K | string> = 1;
type Listed<K extends K[]> = 1;
type Keyed<K extends keyof K> = 1;
type Mapped<K extends { [P in K]: number }> = 1;
type Kept<K extends { [P in keyof K]: number }> = 1;
type Self<K> = K;
type Through<K extends Self<K>> = 1;
export function crossed<K extends K, V extends W, W extends V>(value: K, other: V, last: W): void {
  console.log(value, other, last);
}
export class Holder<K extends K> {
  read<V extends V>(value: K, other: V): void {
    console.log(value, other);
  }
}
export interface Reader<K extends K> {
  held: K;
  read<V extends V>(value: V): void;
}
export const arrow = <K extends K>(value: K): K => value;
export type Call = <K extends K>(value: K) => K;

enum Level {
  Low,
}
export type Texts<K, S extends string> = [
  `a${string[]}`,
  `a${{ a: 1 }}`,
  `a${symbol}`,
  `a${K}`,
  `a${S}`,
  `a${unknown}`,
  `a${never}`,
  `a${null | undefined | true | 1n}`,
  `a${string | string[]}`,
  `a${object}`,
  `a${() => void}`,
  `a${keyof K}`,
  `a${keyof K & string}`,
  `a${keyof string[]}`,
  `a${Level}`,
  `a${Date}`,
];

export type Used = [Chosen<1>, Grown<1>, Table, Loose, Later, Nested, Back, Closed, Inner, Sized, Picked, Counted];
export type Bounds = [Same<1>, Crossed<1, 1>, Held<never>, Joined<string>, Listed<never>, Keyed<never>, Mapped<never>];
export type Rest = [Kept<{ a: 1 }>, Through<1>];
