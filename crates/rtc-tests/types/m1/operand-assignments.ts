// What an operand that may not run assigns joins what the variable holds when it does not.
declare function maybe(): string | undefined;
declare const c: boolean;
let a = maybe(); a ?? (a = "x"); a.length;
let b = maybe(); b || (b = "x"); b.length;
let d = maybe(); d && (d = undefined); const d1: null = d;
let e = maybe(); e = "x"; c && (e = undefined); e.length;
let f = maybe(); c ? (f = "x") : (f = "y"); f.length;
let g = maybe(); c ? (g = "x") : (g = undefined); g.length;
let h = maybe(); c ? (h = "x") : 1; h.length;
let i = maybe(); const total = 1 + (i = "x").length; i.length;
let j = maybe(); if (c && (j = "x")) { j.length; } j.length;
let k = maybe(); a && (b && (k = "x")); k.length;
function l(x: string | undefined) { x ?? (x = "a"); const y: null = x; return y; }
export { d1, l, total };
