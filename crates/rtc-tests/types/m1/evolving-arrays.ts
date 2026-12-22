let r = [];
r[0] = 1;
r[1] = "a";
const s: string = r;
const t = [];
t.push(1);
const u: string = t;
const e = [];
const e1: string[] = e;
function f() { const w = []; w.push("a"); return w; }
const g: number[] = f();
function h() { const w = []; function k() { return w; } return k; }
const o = { m() { return 1; }, n(x: number) { throw new Error("a"); } };
const p: string = o.m();
const q: string = o.n(1);
let i = 1;
[i] = [i + 1];
i + 1;
function f1<T>(x: T) { return x && x instanceof Object && "a" in x; }
export {};
