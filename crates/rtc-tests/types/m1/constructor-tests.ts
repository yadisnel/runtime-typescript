// What a comparison of the constructor of a value tells, and the variables that count as assigned: after a condition on
// them, before a !, and in code that never runs.
class A { a = 1; }
class B extends A { b = 2; }
class C { c = 3; }
declare let x: A | B | C | number | "k" | boolean | string[];
if (x.constructor === A) { const y: null = x; }
if (x["constructor"] == B) { const y: null = x; }
if (C === x.constructor) { const y: null = x; } else { const y: null = x; }
if (x.constructor === Number) { const y: null = x; }
if (x.constructor === String) { const y: null = x; }
if (x.constructor === Boolean) { const y: null = x; }
if (x.constructor === Array) { const y: null = x; }
if (x.constructor === Object) { const y: null = x; }
if (x.constructor !== A) { const y: null = x; }
let u: number | string;
if (u.constructor === Number) { u.toFixed(); }
let w: string;
w!.length;
(w!).length;
function dead() { let v: string; if (true) { v = "a"; } else { v.length; } return; v.length; }
let cond: boolean;
function loop() { while (cond) { while (cond) { if (cond) { return 1; } } } return 0; }
function other() { if (cond !== undefined) { return cond; } return cond; }
