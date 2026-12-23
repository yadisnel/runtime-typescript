// A type parameter shares the names of the body of its function, and is not named as a type of the language.
export function a<T>(): void {
  interface T {}
}
export function b<T>(): void {
  type T = string;
}
export function c<T>(): void {
  class T {}
}
export function d<T>(): void {
  enum T {}
}
export function e<T>(): void {
  {
    interface T {}
  }
}
export const f = <T>() => {
  type T = 1;
};
export class M {
  m<T>(): void {
    interface T {}
  }
}
export function g<string>(x: string): string {
  return x;
}
export type G<number> = 1;
export interface H {
  h<boolean>(): void;
}

// A type declared where no block holds it is still a type of the list around.
export function lone(on: boolean): void {
  if (on) type A = string;
  else type B = number;
  while (on) interface C {
    n: number;
  }
  const values: [A, B, C] = ["", 1, { n: 1 }];
  const wrong: A = 1;
}
if (f) type Top = string;
export const top: Top = 1;
label: type Labelled = string;
export const labelled: Labelled = "";
