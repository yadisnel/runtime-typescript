// A spread tuple gives its elements one by one, to a call and to another tuple.
declare const pair: [number, string];
declare const list: number[];
declare const maybe: readonly [boolean];
function both(count: number, name: string, last = true): string { return `${count}${name}${last}`; }
function many(first: number, ...rest: string[]): number { return first + rest.length; }
function same<A, B>(a: A, b: B): [A, B] { return [a, b]; }
class Point { constructor(readonly x: number, readonly name: string) {} }

const fits: null = both(...pair);
const longer: null = both(...pair, ...maybe);
const rest: null = many(...pair, "b");
const inferred: null = same(...pair);
const made: null = new Point(...pair);
const wrong = both(...maybe, "a");
const few = both(...maybe);
const over = both(...pair, true, 1);
const swapped = both("a", ...pair);
const unknownLength = both(...list);
const unknownRest = many(...list);
const triple: [string, number, string] = ["t", ...pair];
const two: [number, string, number, string] = [...pair, ...pair];
const short: [number] = [...pair];
const misfit: [string, string] = [...pair];
const plain: null = [...pair, true];
const fixed: null = [...pair, true] as const;
export { fits, longer, rest, inferred, made, wrong, few, over, swapped, unknownLength, unknownRest, triple, two, short,
  misfit, plain, fixed };
