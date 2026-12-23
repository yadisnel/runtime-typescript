// The error of an assignment or a sequence is where the value it gives has it, and a value of type `never` is
// iterated only by an array literal.
let kept: { size: number } | undefined;
export const holder: { box: { size: number } } = { box: (kept = { size: "a" }) };
export const fits: { box: { size: number } } = { box: (kept = { size: 1 }) };
declare let count: number;
export const last: { size: number } = (count++, { size: "a" });

declare const none: never;
declare function take(...values: number[]): void;
export const copied = [...none];
take(...none);

class Task<T> extends Promise<T> {}
export async function run<T>(): Task<T> {
  return;
}
export async function list(): number[] {
  return [1];
}
