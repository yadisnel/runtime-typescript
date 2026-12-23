// A mapped type over the keys of a type parameter waits for it: it is worked out once the parameter is known, and until
// then it is no type that anything fits.
type Held<T> = { held: T };
type Each<T extends readonly unknown[]> = { [K in keyof T]: Held<T[K]> };
type Loose<T> = { [K in keyof T]?: T[K] };
type Frozen<T> = { readonly [K in keyof T]: T[K] };

const pair: Each<[number, string]> = [{ held: 1 }, { held: "a" }];
const wrong: Each<[number, string]> = [{ held: 1 }, { held: 2 }];
const list: Each<number[]> = [{ held: 1 }];

declare function each<T extends readonly unknown[]>(of: T): Each<T>;
const got = each([1, 2]);
const first: number = got[0]!.held;
const bad: string = got[0]!.held;

function inside<T extends readonly unknown[]>(of: T): Each<T> {
  const count: number = each(of).length;
  const text: string = each(of).length;
  count;
  text;
  return each(of);
}
function made<T extends readonly unknown[]>(of: T): Each<T> {
  return of.map((held) => ({ held }));
}
function loose<T>(given: T): Loose<T> {
  return given;
}
function unlike<T>(given: T): Loose<T> {
  given;
  return 1;
}
function frozen<T extends { size: number }>(given: Frozen<T>): number {
  given.size = 2;
  return given.size + given.other;
}
export const all = [pair, wrong, list, first, bad, inside([1]), made([1]), loose({ a: 1 }), unlike(1), frozen({ size: 1 })];
