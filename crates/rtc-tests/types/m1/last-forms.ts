function beforeDeclaration(): number {
  const early = later;
  const later = 1;
  return early;
}
const sum = undefined + 1;
type Settings = { name?: string };
declare const settings: Settings;
settings.name = 5;
function fromBox<T>(box: { inner: T }): T {
  return box.inner;
}
const fromNumber: string = fromBox(5);
function either<A, B>(value: A | B): A {
  return value as A;
}
const eitherValue: string = either(1);
function orText<T>(value: T | string): T {
  return value as T;
}
declare const text: string;
const textOnly: number = orText(text);
function widest<T>(first: T, second: T): T {
  return first ?? second;
}
const widened: string = widest(1, 5 as number);
function firstLength<T extends string[]>(items: T): number {
  return items[0].length;
}
export { firstLength };
export { beforeDeclaration, sum, fromNumber, eitherValue, textOnly, widened };
