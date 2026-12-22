interface Stuff { a?: () => Promise<number[]>; b: () => Promise<string>; }
interface Dat { z(): number; y(): string; }
const x1: Stuff | Dat = { a() { return [123]; }, b: () => "hello" };
const x2: Stuff | Date = { a() { return [123]; }, b: () => "hello" };
const x3: Stuff | Date = { b: () => "hello" };
const x4: Stuff | Dat = { b: () => "hello" };
export {};
