// @filename: values.ts
export const one = 1;
export default class {
  size = 1;
}
// @filename: ambient.d.ts
declare class Remote {
  fetch(): string;
}
// @filename: main.ts
export * as values from "./values";
export { other } from "./missing";
missingCounter++;
declare const big: bigint;
const negated: number = -big;
declare const nullable: { a: number } | null;
const fromNullable: number = nullable?.a;
declare const present: { a: number };
const fromPresent: string = present?.a;
const early = new Later();
class Later {}
function unassigned(): void {
  let u: unknown;
  const readU = u;
  let e: Missing;
  const readE = e;
}
function callsParam<T extends () => number>(make: T): string {
  return make();
}
function over(a: number): number;
function over(a: string, ...rest: number[]): string;
function over(a: number | string, ...rest: number[]): number | string {
  return a;
}
over();
over("a", "b");
const callable: { (): void; a: number } = { a: 1 };
const single: [number] = [...[1]];
declare const frozen: readonly number[];
const texts: string[] = frozen;
const target: { a: number } = {
  a: 1,
  run(): void {},
};
let flag: boolean | undefined;
flag ||= true;
const counter = { n: 0 };
counter.n += 1;
class Overloads {
  pick(): void;
  pick(value: number): void;
  pick(value?: number): void {}
}
class Parent {
  size = 1;
}
const parentKey = "dynamic";
class Kid extends Parent {
  [parentKey]: string;
  fresh!: number;
  copy = this["size"];
  get state(): number {
    if (this.size > 1) {
      return 1;
    } else {
      return 2;
    }
  }
  get guarded(): number {
    try {
      this.size = 2;
    } catch {
      return 1;
    }
    return 2;
  }
}
function leaving(flag: boolean): number {
  try {
    if (flag) {
      return 1;
    }
  } finally {
    return 2;
  }
}
function loopsForever(): number {
  while (true) {}
}
function bothBranches(flag: boolean): number {
  if (flag) {
    throw new Error("a");
  } else {
    return 1;
  }
}
export { negated, fromNullable, fromPresent, early, unassigned, callsParam, callable, single, texts, target, flag };
export { Overloads, Kid, leaving, loopsForever, bothBranches };
