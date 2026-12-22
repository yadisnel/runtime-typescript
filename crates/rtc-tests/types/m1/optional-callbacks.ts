// A misfit callback for an optional parameter or property is reported whole.
declare function a(cb?: (n: number) => number): void;
declare function b(cb: ((n: number) => number) | string): void;
declare function c(cb: ((n: number) => number) | undefined): void;
a((n) => "x");
b((n) => "x");
c((n) => "x");
const d: { f?: (n: number) => number } = { f: (n) => "x" };
const e: ((n: number) => number) | undefined = (n) => "x";
const g: (n: number) => number = (n) => "x";
export { d, e, g };
