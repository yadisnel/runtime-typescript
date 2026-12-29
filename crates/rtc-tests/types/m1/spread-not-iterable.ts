// TS2488 for a spread of what nothing iterates, also where no rest parameter takes it.

declare function none(): number;
declare function one(a: number): number;
declare function many(a: number, ...rest: string[]): number;
declare const nothing: undefined;
declare const five: 5;
declare const list: number[] | undefined;
export const a = none(...nothing);
export const b = none(...five);
export const c = none(...list);
export const d = one(...nothing);
export const e = one(...five);
export const f = one(...list);
export const g = many(...five);
export const h = many(1, ...five);
export const i = many("a", ...five);
export const j = none(...[1]);
declare const strings: string[];
export const k = none(...strings);
class Zero {}
class Two { constructor(a: number, b: number) { one(a + b); } }
export const l = new Zero(...five);
export const m = new Two(...five);
export const n = [1, ...five, ...list];
export const o = Math.max(...five);
