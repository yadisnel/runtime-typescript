// A boolean variable holds the value last assigned to it, and a property tells of its union by its truth.
let y = true; const a: false = y; const b: null = y && 1; 
let z: boolean = false; const c: null = z; z = true; const d: null = z;
function f() { let w = false; for (let i = 0; i < 3; i++) { const e: null = w; w = true; } const g: null = w; }
function h(x: boolean | string) { x = true; const e: null = x; let q: boolean | number = true; const r: null = q; }
const l = ["a" as const, "b" as const]; const l1: null = l;
type K = { kind: "a" }; declare const k: K; const l2: null = [k.kind];
const o = { p: true }; o.p = false; const p1: null = o.p;
let v = true; const t = () => { const e: null = v; };
type D = { value: string; err?: never } | { value?: never; err: { foo: unknown } & { baz: unknown } };
function n(r: D): string { if (r.err) { console.log(r.err); return ""; } return r.value; }
type E = { a: string[]; b?: undefined } | { b: string[]; a?: undefined };
function m(r: E) { return r.a ? r.a.length : r.b.length; }
type G = { a: string; b?: undefined } | { b: string; a?: undefined };
function s(r: G) { return r.a ? r.a.length : r.b.length; }
type H = { a: { x: 1 }; t: 1 } | { a: string; t: 2 };
function u(r: H) { if (!r.a) { const e: null = r; } else { const e: null = r; } }
