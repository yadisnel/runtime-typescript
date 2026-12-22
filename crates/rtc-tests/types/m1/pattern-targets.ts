let n = 1;
[n] = ["a"];
({ n } = { n: "a" });
({ a: n } = { a: "b" });
[n = "x"] = [1];
const o = { p: 1, q: "a" };
[o.p, o.q] = [1, 2];
({ a: o.p, b: [o.q] } = { a: "x", b: [1] });
const k = 1;
[k] = [2];
({ k } = { k: 2 });
let rest: number[];
[n, ...rest] = [1, "a"];
[...rest] = [1, 2];
let r2: { b: number };
({ a: n, ...r2 } = { a: 1, b: "c" });
[missing] = [1];
({ missing2: n = 3 } = {});
({ missing3: n } = {});
let u: string | number = 1;
[u] = ["a"];
u.length;
const arr = [1, 2];
[n, n] = arr;
[n] = [];
[arr[0], arr[1]] = [arr[1], arr[0]];
[arr[0]!, arr[1]!] = [arr[1]!, arr[0]!];
[f()] = [1];
function f() { return 1; }
for ([n] of [["a"]]) { }
for (const [a, b] of [[1, 2]]) { const c: string = a; }
class R { readonly x = 1; #y = 1; m() { [this.x] = [2]; [this.#y] = ["a"]; } }
export {};
