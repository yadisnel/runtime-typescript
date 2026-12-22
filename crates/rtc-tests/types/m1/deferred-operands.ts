export function keys<T extends { x: number }, K>(key: string, count: number, flag: boolean): void {
  const own = key as keyof T;
  const other = count as keyof K;
  const wrong = flag as keyof T;
}
type Both<S> = Lowercase<`f${S & string}` & `${S & string}f`>;
type Is<S> = Both<S> extends "f" ? 1 : 0;
export const both: Both<""> = "f";
export const wrongBoth: Both<""> = "g";
export const is: Is<""> = 1;
type Event<K extends string> = `on${Capitalize<K>}`;
export const event: Event<"click" | "key"> = "onClick";
export const wrongEvent: Event<"click" | "key"> = "onclick";
export function on<K extends string>(name: Event<K>, key: K): void {}
on("onClick", "click");
declare const some: string | number | ReadonlyArray<string | number>;
if (Array.isArray(some)) {
  const reversed = some.slice().reverse();
  const wrong: string = some;
} else {
  const wrong: string = some;
}
declare const texts: string | string[];
if (Array.isArray(texts)) {
  const length: number = texts.push("a");
} else {
  const text: string = texts;
}
export function first<T extends string | string[]>(value: T): string {
  if (Array.isArray(value)) {
    return value.join("");
  }
  return "";
}
