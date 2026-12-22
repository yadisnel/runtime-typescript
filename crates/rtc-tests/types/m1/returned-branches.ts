// Each branch of a returned conditional is checked against the return type.
function a(v: boolean): string { return v ? 1 : "x"; }
function b(v: boolean): string { return (v ? 1 : v ? 2 : "x"); }
const c = (v: boolean): string => v ? 1 : "x";
const d = (v: boolean): string => (v ? "y" : 3);
async function e(v: boolean): Promise<string> { return v ? 1 : "x"; }
function f(v: boolean): { n: string } { return v ? { n: 1 } : { n: "x" }; }
const g: string = c(true) ? 1 : "x";
export { a, b, c, d, e, f, g };
