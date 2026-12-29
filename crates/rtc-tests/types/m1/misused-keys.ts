// A key is a text, a number or a symbol: any other value names no property.
declare const point: { x: number; y: number };
declare const list: number[];
declare const ages: Record<"a" | "b", number>;
declare const flag: boolean;
declare const name: "a" | undefined;
declare const mixed: "a" | boolean;
declare const nothing: void;
declare const big: 1n;

export const byFlag = [point[flag], list[true], "text"[flag], [1, 2][null], ages[undefined]];
export const byBig = [point[1n], list[big], point[-1n], ages[(2n)]];
export const byObject = [point[{}], list[[0]], ages[() => 1], list[new Date()], (1)[flag]];
export const byEither = [ages[name], ages[mixed], point[nothing]];
export const byName = name === undefined ? 0 : ages[name];
ages[flag] = 1;
ages[name] = 1;
list[big] += 1;
list[big]++;

class Counter {
  static readonly start = 1;
}
export const fromClass = Counter[flag];

export function open<T extends boolean, U, K extends "a">(truth: T, any: U, key: K): void {
  ages[truth] = 1;
  ages[any] = 1;
  ages[key] = 1;
  console.log(truth in ages, any in ages, key in ages);
  console.log({ [truth]: 1 }, { [any]: 1 }, { [key]: 1 });
}

export const literals = [{ [1n]: 1 }, { [flag]: 1 }, { [mixed]: 1 }, { [null]: 1 }, { ["a"]: 1 }, { [2]: 1 }];
export const expected: { a: number } = { a: 1, [flag]: 2 };
export const methods = {
  [flag]() {
    return 1;
  },
  get [big]() {
    return 1;
  },
};
export const named = { 1n: 1 };
export class Named {
  1n = 1;
}
export interface Signed {
  1n: number;
}
export function parts({ 1n: one }: { a: number }): unknown {
  return one;
}

export const inside = [1n in point, flag in point, name in point, null in point, ({}) in point, "x" in point, 1 in list];
