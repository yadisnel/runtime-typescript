function base(n: number) { if (n === 0) { return 3; } return base(n - 1); }
const a: string = base(2);
function never(n: number) { return never(n); }
const b: never = never(1);
const held = (n: number) => { if (n > 0) { return (held(n - 1)); } return 0; };
const c: string = held(1);
const only = () => { return only(); };
const d: string = only();
async function later(n: number) { if (n > 0) { return await later(n - 1); } return 1; }
const e: string = later(1);
function outer(n: number) { const inner = () => { return outer(n); }; return inner(); }
function shadow(shadow: () => string) { return shadow(); }
const f: number = shadow(() => "a");
function inside() { return [inside][0]!(); }
class A { m() { return this.m(); } get g() { return this.g; } }
export { a, b, c, d, e, f, outer, inside, A };
