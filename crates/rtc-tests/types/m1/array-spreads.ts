declare const later: Promise<number>;
const bad: Promise<number> = later.then((n) => n.toFixed());
const bad2: Promise<number> = later.then(() => "a");
const bad3: number = later.then((n) => n.toFixed());
declare const s: Promise<string>;
const bad4: Promise<number> = s;
const g = later.then((n) => n.toFixed());
const bad5: Promise<number> = g;
declare const strs: string[];
const a1: number[] = [1, ...strs];
const a2: number[] = [...strs, 1];
const a3: number[] = ["x", ...strs];
const a4: number[] = ["x", ...[1]];
declare const it: Set<string>;
const a5: number[] = [...it];
const a6: number[] = [1, ...it, "z"];
function f(x: number[]): void {}
f([1, ...strs]);
f([...strs]);
