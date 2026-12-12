function triple(): void {
  let a = 1;
  let a = 2;
  let a = 3;
}
const frozen: ReadonlyArray<number> = [1];
frozen.push(2);
type Repeated = {
  x: number;
  x: string;
  x: number;
  y: Unknown;
  y: number;
};
const dynamicKey = "k" + "1";
type Computed = {
  [dynamicKey]: number;
  [dynamicKey](): void;
};
type RestPattern = (...[first]: number[]) => void;
const ab = 1;
const near: number = abc;
const shortName = 1;
const far: number = s;
function logged(value: undefined, context: ClassFieldDecoratorContext): (initial: number) => string {
  return (initial) => String(initial);
}
class Decorated {
  @logged count: number = 1;
  @logged static shared: number = 2;
}
const settings = { ...{ a: 1 }, run(): number { return 1; } } satisfies { a: number; run(): number };
const spreadTyped: { a: number; b: string } = { ...{ a: 1 }, b: 2 };
declare const other: { b: number };
const fromUnknown: { a: number } = { ...other };
let total: number | undefined;
total += 1;
export { spreadTyped, fromUnknown };
export { triple, frozen, near, far, Decorated, settings, total };
export type { Repeated, Computed, RestPattern };
