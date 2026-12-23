// An indexed access of an intersection is that of each of its parts, and what one part takes is not enough.

type Problems<T> = { [P in keyof T]: string | undefined } & { whole: string | undefined };
function clear<T>(problems: Problems<T>, key: keyof T, text: (string | undefined) & Problems<T>[keyof T]): void {
  problems[key] = undefined;
  problems.whole = undefined;
  problems[key] = text;
  const read: string | undefined = problems[key];
  console.log(read);
}

interface Loaded<T> {
  item?: T;
}
declare class Holder<S> {
  update<K extends keyof S>(change: Pick<S, K>): void;
  state: S;
}
class Shelf<T extends object, S> extends Holder<S & Loaded<T>> {
  put(item: T): void {
    this.update({ item: item });
    const held: T | undefined = this.state.item;
    console.log(held);
  }
}
class Plain<T extends object> extends Holder<Loaded<T>> {
  put(item: T): void {
    this.update({ item: item });
  }
}

// A conditional type inside a generic signature is the one of the other only when both compare with the same type.
declare const one: <T>() => T extends { a: string } ? 0 : 1;
export const same: <T>() => T extends { a: string } ? 0 : 1 = one;
export const other: <T>() => T extends { a: number } ? 0 : 1 = one;
export const wide: <T>() => 0 | 1 = one;
export { clear, Shelf, Plain };
export function pick<S, T extends object>(item: T, a: Pick<S & Loaded<T>, "item">, b: (S & Loaded<T>)["item"], f: <K extends keyof (S & Loaded<T>)>(c: Pick<S & Loaded<T>, K>) => void): void {
  const x: Pick<S & Loaded<T>, "item"> = { item: item };
  const y: (S & Loaded<T>)["item"] = item;
  const z: T | undefined = a.item;
  const w: T | undefined = b;
  f({ item: item });
  console.log(x, y, z, w);
}

// What is known of a type parameter fits a union of intersections member by member, never through the parameter again.
export function marked<S, T extends object, V extends 1 | 2>(item: T, value: V): void {
  const either: (S & T) | (S & undefined) = item;
  const texts: (S & T) | (S & string) = item;
  const split: (1 & V) | (2 & V) = value;
  console.log(either, texts, split);
}

// The keys of a `Pick` are those the value has.
interface Counter {
  count: number;
  label: string;
}
declare function change<K extends keyof Counter>(part: Pick<Counter, K>, only?: K): K;
const changed: "count" = change({ count: 1 });
const notLabel: "label" = change({ count: 1 });
change({ count: "1" });
change({ count: 1, label: "a" });
change({ size: 1 });
change({ count: 1 }, "label");
console.log(changed, notLabel);
