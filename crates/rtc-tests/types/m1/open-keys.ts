// A key of a type parameter may name more than what its constraint has (TS2322, TS2339, TS2344, 007 T006).

interface Named {
  name: "one";
}
function any<T extends Named, K extends keyof T>(from: T, key: K): string {
  const value = from[key];
  value.length;
  return value;
}
function every<T extends Named>(from: T, key: keyof T): string {
  return from[key];
}
function texts<T extends Named, K extends keyof T & string>(from: T, key: K): string {
  return from[key];
}
function listed<T extends string[], K extends keyof T>(from: T, key: K): string {
  return from[key];
}
function written<T extends Named, K extends keyof T>(from: T, key: K): void {
  from[key] = "one";
}
function known<T extends Named, K extends "name">(from: T, key: K): string {
  return from[key];
}
function fixed<K extends keyof Named>(from: Named, key: K): string {
  return from[key];
}
function same<T extends Named, K extends keyof T>(from: T, key: K): T[K] {
  return from[key];
}

interface Groups {
  first: { one: (value: string) => 1; two: (value: string) => 2 };
  second: { one: (value: string) => 3 };
}
type Given<G extends keyof Groups, K extends keyof Groups[G]> = ReturnType<Groups[G][K]>;
type GivenOfOne<K extends keyof Groups["first"]> = ReturnType<Groups["first"][K]>;
type Text<T extends string> = T;
type Unsigned<T extends Named, K extends keyof T> = Text<T[K]>;

export type { Given, GivenOfOne, Unsigned };
void [any, every, texts, listed, written, known, fixed, same];
