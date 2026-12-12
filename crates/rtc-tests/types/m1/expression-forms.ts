declare const maybe: { inner: { value: number } } | undefined;
const deep: number = maybe?.inner.value;
declare const pair: [number, string];
declare const index: number;
const anyOfPair: number = pair[index];
function optional(a: number, b?: number): number {
  return a + (b ?? 0);
}
optional(1, 2, 3);
function over(a: number): number;
function over(a: string, ...rest: string[]): string;
function over(a: number | string, ...rest: string[]): number | string {
  return rest.length > 0 ? a : a;
}
const overText: number = over("a", "b", "c");
over(true);
const spreadPair: [number, number] = [...[1, 2]];
const short = 5;
const shaped: { short: string } = { short };
const withMethod: { run(): number } = {
  run(): string {
    return "x";
  },
};
const concatenated: number = 1 + "s";
const nothing = null;
const added: number = nothing + 1;
const fixed = 1;
fixed = 2;
const checkedBody: { run(): number } = {
  run(): number {
    const inner: string = 1;
    return 1;
  },
};
const sized: { size: number } = {
  get size(): string {
    return "s";
  },
};
declare const nullable: number | null;
declare const both: number | null | undefined;
declare const box: { a: number } | null;
const nullSum = nullable + 1;
const bothSum = both + 1;
const literalSum = null + 1;
const fromBox = box.a;
export { checkedBody, sized, nullSum, bothSum, literalSum, fromBox };
export { deep, anyOfPair, overText, spreadPair, shaped, withMethod, concatenated, added };
