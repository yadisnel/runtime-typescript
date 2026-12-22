// An assignment used as a condition tells of its target what the condition tells.
declare function maybe(): string | undefined;
declare function either(): string | number | null;
class Holder { part: string | undefined; read(): number { if ((this.part = maybe())) { return this.part.length; } return this.part.length; } }
let a = maybe(); if ((a = maybe())) { a.length; } else { a.length; }
let b = either(); while ((b = either()) !== null) { b.toString(); } const b1: string = b;
let c = either(); if (typeof (c = either()) === "string") { c.length; } else { c.length; }
let d = maybe(); if (!(d = maybe())) { d.length; } else { d.length; }
let e = maybe(); if ((maybe(), (e = maybe()))) { e.length; }
let f = maybe(); if ((f ??= maybe())) { f.length; } f.length;
let g = 1; if ((g += 1)) { g.toFixed(); }
export { b1, Holder };
