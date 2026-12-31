// What has no base has no `super`.
super.x;
const a = { m(): void { super.toString(); }, f: () => { super.toString(); } };
const f = (): void => { super.x; };
function g(): void { super.x; }
class A { m(): void { super.toString(); } }
export {};
