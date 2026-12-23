// What is inferred from a variable that holds true or false, and what loops and functions do with it.
function f(y: boolean) { if (y) { let b = y; b = false; } }
let y = true; let b = y; b = false; 
let x: boolean = false; let c = x; c = true; const o = { x }; o.x = true; const l = [x]; l.push(true);
function g() { let z = false; return z; }
const g1: false = g();
function id<T>(t: T): T { return t; }
let i = id(y); i = false;
let done = false; [1].forEach(() => { done = true; }); if (done) { console.log(done); }
if (done === true) { console.log("x"); }
let k = false; while (!k) { if (Math.random() > 0.5) { k = true; } } 
let m = false; for (const n of [1, 2]) { if (m) { console.log(n); } m = n > 1; } if (m) { console.log(m); }
let p = false; do { p = !p; } while (p);
let r = false; const s = () => { r = true; }; s(); if (r) { const q: null = r; }
class A { v = false; w() { this.v = false; this.u(); if (this.v) { const q: null = this.v; } } u() { this.v = true; } }
let t: boolean | string = true; let t1 = t; t1 = false;
let u = true; u &&= false; const u1: null = u;
let v = true as const; let v1 = v; 
function h(cond: boolean) { let w = true; if (cond) { w = false; } const q: null = w; let z = w; z = true; switch (w) { case true: break; } }
