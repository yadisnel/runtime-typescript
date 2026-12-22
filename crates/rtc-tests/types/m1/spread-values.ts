// What a spread copies into an object literal must fit what is expected of it.
declare const a: { sn: boolean }; declare const b: { sn: string }; declare const u: { sn: number | undefined }; declare const o: { sn?: number };
const p = { ...b, ...u }; const p1: { sn: string | number } = p;
const p2: { sn: string | number } = { ...b, ...u };
const p3: { sn: string | number } = { ...u };
const p4: { sn: string | number } = { x: 1, ...b, ...o };
const p5: { sn: string | number } = { ...o };
const p6: null = { ...b, ...o };
const p7: { sn: number } = { ...b };
const p8: { sn: number } = { ...b, sn: undefined };
const p9: { sn: number } = { ...b, sn: 1 };
const q: { sn: number; z: string } = { ...u, z: 1 };
const r: { sn: number; z: string } = { z: 1, ...u };
function g(f: { foo: number }, h: { foo: number | undefined }) { f = { ...f, ...h }; f = { ...h }; return f; }
g({ ...{ foo: undefined } }, { foo: 1 });
let v: string | boolean; const w: string = typeof v !== "boolean" ? v : "";
declare const c: boolean; declare const n: { sn: number } | undefined; declare const un: { sn: number } | { sn: string; t: 1 };
const s1: { sn: number } = { ...(c ? { sn: 1 } : {}) };
const s2: { sn?: number } = { ...(c ? { sn: 1 } : {}) };
const s3: { sn: number } = { ...(c && { sn: 1 }) };
const s4: { sn: number } = { ...n };
const s5: { sn: number } = { sn: 1, ...n };
const s6: { sn: string } = { sn: "", ...n };
const s7: { sn: number } = { ...un };
const s8: { sn: number } = { ...un, sn: 1 };
const s9: { sn?: number } = { ...o };
const t1: { sn?: number } = { ...u };
const t3: { sn: number } = { ...{ ...b } };
const t4: { k: { sn: number } } = { k: { ...b } };
class M { sn = ""; m() { return 1; } } const t5: { sn: number } = { ...new M() }; const t6: { sn: string; m(): number } = { ...new M() };
const t7: { a: 1; sn: number } = { ...b };
const t8: { sn: number } = { ...b, get sn() { return 1; } };
const t9: { sn: string } = { ...b, ...n };
interface Lit { a: "a"; f: (x: string) => number }
const w1: Lit = { ...{ a: "a", f: (x) => x.length } }; const w2: Lit = { ...{ a: "b" }, f: (x) => x.length };
