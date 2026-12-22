type K = { kind: "a" | "b"; go(n: number): string };
declare function take(f: () => K): void; declare function later(f: () => Promise<K>): void; declare function many(f: () => Generator<K>): void; declare function either<T>(f: () => T | Promise<T>): T;
take(() => { return { kind: "a", go(n) { const x: 0 = n; return ""; } }; }); take(function () { return { kind: "c", go: (n) => "" }; });
later(async () => { return { kind: "a", go: (n) => { const x: 0 = n; return ""; } }; }); later(async () => { return { kind: "c", go: (n) => "" }; });
many(function* () { yield { kind: "a", go: (n) => { const x: 0 = n; return ""; } }; }); many(function* () { yield* [{ kind: "a", go: (n) => "" }]; });
const f: () => (x: string) => number = () => { return (x) => x.length; }; const g: () => "a" | "b" = () => { return "a"; }; const h: () => "a" = () => { return "b"; };
export const i: 0 = either(() => { return 1; }); export const j: 0 = either(async () => { return "a"; }); export const k: () => void = () => { return (x: string) => x; };
const l: () => [number, string] = () => { return [1, "a"]; }; const m: (() => number[]) = function () { if (g()) { return []; } return [1]; }; export const n = [f, h, l, m];
