// The type arguments of an alias that names itself, and one that has no end.
type Leaf<T extends { value: number }> = T extends { inner: infer I extends { value: number } } ? Leaf<I> : T["value"];
const leaf: Leaf<{ value: 1; inner: { value: 2 } }> = 2;
const wrongLeaf: Leaf<{ value: 1; inner: { value: 2 } }> = 1;
let lacking: Leaf<{ inner: 1 }>;

type Deep<T extends object> = { [K in keyof T]: T[K] extends object ? Deep<T[K]> : T[K] };
const deep: Deep<{ first: { second: 1 } }> = { first: { second: 1 } };
let shallow: Deep<1>;
const second: 2 = deep.first.second;

type Nested<T, N extends number = 3> = { 0: T; 1: Nested<T[], 0> }[N extends 0 ? 0 : 1];
const nested: Nested<number> = [1];
const flat: Nested<number> = 1;
let depth: Nested<number, "many">;
let none: Nested;
let many: Nested<number, 0, 1>;

type Endless<T extends "yes", U> = { yes: Endless<T, Endless<T, U>> }[T];
let endless: Endless<"yes", {}>;
let unfit: Endless<"no", {}>;

void [leaf, wrongLeaf, second, nested, flat];
