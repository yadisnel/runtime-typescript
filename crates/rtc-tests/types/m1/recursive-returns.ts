function lazy() { return () => lazy(); }
const a: string = lazy()()();
const s = lazy();
const t = s();
function pair() { return { next: () => pair(), value: 1 }; }
const p: string = pair().next().next().value;
function viaName() { const g = () => viaName(); return { g }; }
const q: string = viaName().g().g;
function eager() { const g = () => eager(); return { value: g() }; }
function used() { const g = () => used(); const n = g().length; return n; }
const arrow = () => () => arrow();
class Node { constructor(readonly n: number) {} later() { return () => this.later(); } }
const r: string = new Node(1).later()();
function ones() { return { head: 1, tail: () => ones() }; }
let o = ones(); o = o.tail(); const h: string = o.head;
export { a, s, t, p, q, eager, used, arrow, r, h };
