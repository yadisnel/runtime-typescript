// What a declared variable or a namespace may be given, and an accessor that is not declared nor has a body.
declare function f(): number;
declare enum E { A = 1, B }
export declare const a = 1, b = -1n, c = E.B, d = "s";
export declare const g = f(), h = { a: 1 }, i = f.length;
export declare const j: number = 1;
export declare let k = 1;
export declare const [l] = [1];
export declare namespace N { const m = 1; const n: number = 1; let o = 2; class C { x = 1; constructor(); y: number; } function p(): void; }
export class Plain { get a(): number; set b(v: number); static get c(): number }
export class Whole { get a(): number { return 1; } }
export declare const [q]: number[] = [1];
export declare const { r }: { r: number } = { r: 1 };
