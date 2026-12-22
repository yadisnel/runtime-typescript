interface Stuff { a?: () => Promise<number[]>; b: () => Promise<string>; }
function foo(): Stuff | Date { return { a() { return [123]; }, b: () => "hello" }; }
interface Handler<T> { take(value: T): void; }
class Base<T> { constructor(h: Handler<T>) {} on(h: Handler<T>): T { throw new Error("x"); } }
class Sub extends Base<string> {
  constructor() { super({ take(v) { v.length; v.foo; } }); }
  m() { super.on({ take(v) { v.length; v.bar; } }); const n: number = super.on({ take() {} }); const k: number = this.on({ take() {} }); }
}
function one(x: "a" | "b") { return x; }
const o1: { p: "a" | "b" } = { p: one("a") };
const pick = (x: "a") => x;
let p1: "a" = pick("a");
const lit = () => "a";
let p2: "a" = lit();
const both = (c: boolean, x: "a") => c ? x : x;
let p3: "a" = both(true, "a");
function lit2(c: boolean) { if (c) return "a"; return "b"; }
let p4: "a" = lit2(true);
let total = [];
for (const s of [1, 2]) { total = [...total, s]; }
let more = [];
for (const s of [1, 2]) { more.length; more[0]; more.push(s); }
const m1: string = more;
let opt = [];
opt?.length;
opt?.push(1);
const [d1 = 2] = [];
const [[d2 = 2], d3] = [[], 1];
const { q: [d4] } = { q: [1] };
const d5: string = d4;
let d6 = 1;
[[d6]] = [[2]];
({ q: [d6] } = { q: [3] });
export {};
