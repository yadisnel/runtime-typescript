// A primitive fits the interface of its wrapper and any other its members fit.
const s: String = "a";
const s2: String = 1;
const n: Number = 1;
const n2: Number = "1";
const b: Boolean = true;
const b2: Boolean = 1;
const g: BigInt = 1n;
const y2: Symbol = "a";
const t: { toString(): string } = true;
const t2: { valueOf(): boolean } = false;
const t3: { valueOf(): number } = false;
const t4: { hasOwnProperty(v: string): boolean } = "a";
const t5: { hasOwnProperty(v: string): boolean } = [1];
export class Base<U extends String> { x: U | undefined; }
export class D extends Base<string> {}
export class F extends Base<number> {}
