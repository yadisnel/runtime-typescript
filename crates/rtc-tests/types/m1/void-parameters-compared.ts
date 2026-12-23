// A last parameter that takes void counts as one that may be left out when functions are compared, as in a call.
const waiting: (() => void)[] = [];
const settled = new Promise<void>((resolve) => {
  waiting.push(resolve);
});
declare const alone: (value: void) => void;
declare const joined: (first: number, value: void | string) => void;
declare const maybe: (value: undefined) => void;
declare const before: (value: void, last: number) => void;
declare const loose: (value: unknown) => void;
const a: () => void = alone;
const b: (first: number) => void = joined;
const c: () => void = joined;
const d: () => void = maybe;
const e: () => void = before;
const f: () => void = loose;
interface Runs {
  run(): void;
}
const h: Runs = { run: alone };
type Takes<F> = F extends () => void ? "yes" : "no";
const i: Takes<typeof alone> = "yes";
const j: Takes<typeof maybe> = "no";
console.log(settled, a, b, c, d, e, f, h, i, j);
