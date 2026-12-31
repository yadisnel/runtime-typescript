// The order of the parameters, and the type of the rest.
function a(b?: number, c: string): void {}
function d(b = 1, c: string): void {}
function e(b?: number, c = "x", f: string, g: number): void {}
const h = (b?: number, c: string): void => {};
class I {
  constructor(b?: number, public c: string) {}
  m(b?: number, { c }: { c: number }): void {}
}
type J = (b?: number, c: string) => void;
interface K {
  m(b?: number, c: string): void;
  new (b?: number, [c]: [string]): K;
}

function l(...b: number): void {}
const n = (...b: string): void => {};
type O = (...b: { a: 1 }) => void;
function p(...b: readonly number[]): void {}
function q<T extends unknown[], U>(...b: T): void {}
function r<T>(...b: T): void {}
function s(...b: [number, string?] | string[]): void {}
export {};
