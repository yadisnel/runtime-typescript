interface A {
  x: number;
  "x": string;
}
type B = { y: number; y: number };
function f<T, T>(a: T): void {}
const o = { a: 1, b: 2, a: 3 };
function g<U, U>(): void {}
export { f, o, g };
export type { A, B };
