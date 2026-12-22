// Function types in messages: in parentheses in a union and in an array.
class C { a = 1; }
type Pair = string | number;
declare const pairs: Pair[];
declare const fs: ((n: number) => number)[];
declare const cs: (typeof C)[];
declare const news: (new () => C)[];
declare const u: (() => void) | string | (new () => C) | typeof C;
declare const over: ({ (a: string): void; (a: number): void })[];
const a: null = pairs; const b: null = fs; const c: null = cs; const d: null = news; const e: null = u; const f: null = over;
export { a, b, c, d, e, f };
