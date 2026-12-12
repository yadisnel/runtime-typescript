// @filename: anonymous-class.ts
export default class {
  value: number = 1;
}
// @filename: anonymous-fn.ts
export default function (): string {
  return 1;
}
// @filename: main.ts
import Anonymous from "./anonymous-class";
import make from "./anonymous-fn";
interface Shape {
  sides: number;
}
const sides = 3;
export { type Shape, sides };
const instance: string = new Anonymous();
const made: number = make();
declare function external(): void;
function narrow(a: number, b: number): void;
function narrow(a: number): void {}
function quiet(): void;
function quiet(): void {}
function caseOf(value: string | null): number {
  switch (value) {
    case null:
      return 0;
    case "a":
      return 1;
  }
  return 2;
}
function firstOf<T extends number[]>(items: T): string {
  for (const item of items) {
    return item;
  }
  return "";
}
const computedKey = "k";
interface Keyed {
  [computedKey](): void;
}
let later!: number;
const [head, ...tail] = [1, 2, 3];
const quick = async (): Promise<number> => "fast";
function early(flag: boolean): number {
  if (flag) {
    return;
  }
  return 1;
}
const spreadOut: (...values: number[]) => void = (...rest) => {};
function patterned({ a }: Missing): number {
  return a;
}
function loops(flag: boolean): number {
  while (true) {
    if (flag) {
      break;
    }
  }
  while (false) {
    return 1;
  }
  try {
    return 2;
  } finally {
    flag = false;
  }
}
function branches(flag: boolean): number {
  if (flag) {
    return 1;
  } else {
    return 2;
  }
}
export { instance, made, external, narrow, quiet, caseOf, firstOf, later, head, tail, quick, early, spreadOut, patterned, loops, branches };
export type { Keyed };
