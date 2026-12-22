class A { x = 1; me() { return this; } add(n: number) { this.x += n; return this; } }
class B extends A { y = "a"; }
const b: B = new B().me();
const n: number = new B().add(1).y;
const c: B = new A().me();
class Own { next(): Promise<{ value: number; done: boolean }> { return Promise.resolve({ value: 1, done: false }); } [Symbol.asyncIterator]() { return this; } }
async function g() { for await (const x of new Own()) { const s: string = x; } }
export {};
