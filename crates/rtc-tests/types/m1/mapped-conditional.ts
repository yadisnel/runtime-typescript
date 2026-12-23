// A mapped type over a list whose template is a conditional type: each element is worked out by itself, and the errors
// name the list or the tuple that it gives.
type Taken<T extends readonly unknown[]> = { [K in keyof T]: T[K] extends number ? number : never };
type Values<T extends readonly { v: unknown }[]> = { -readonly [K in keyof T]: T[K] extends { v: infer V } ? V : never };

declare const list: Taken<number[]>;
declare const pair: Taken<[number, string]>;
declare const values: Values<readonly [{ v: number }, { v: boolean }]>;

const text: string = list;
const first: string = list[0];
const second: string = pair;
const flag: string = values[1];
values[0] = "no";
export const fine: [number, boolean] = values;

function each<T extends readonly { v: unknown }[]>(given: T): Values<T> {
  return given;
}
const read: [number, string] = each([{ v: 1 }, { v: "a" }] as const);
const wrong: [string, number] = each([{ v: 1 }, { v: "a" }] as const);
export const all = [text, first, second, flag, read, wrong];
