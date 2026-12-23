// `key in value` keeps the members of a union that have the property: by a symbol, in generics and in lists.
const mark: unique symbol = Symbol("mark");
interface Marked<T> { [mark]: T }
interface Plain<T> { next(): T }
interface Box<T> { held: T }
interface Bag<T> { other?: T }

export function iterable<T>(value: Plain<T> | Iterable<T>): Plain<T> | Iterator<T> {
  if (Symbol.iterator in value) { const all: Iterable<T> = value; return all[Symbol.iterator](); }
  return value;
}
export function own<T>(value: Marked<T> | Plain<T>): T {
  return mark in value ? value[mark] : value.next();
}
export function boxed<T>(value: Box<T> | Plain<T>): T {
  return "held" in value ? value.held : value.next();
}
export function wrong<T>(value: Box<T> | Plain<T>): T {
  return "held" in value ? value.next() : value.held;
}
export function list(value: number[] | Box<number>): number {
  return "length" in value ? value.length : value.held;
}
export function named(value: Bag<number> | Box<string>): string {
  if ("other" in value) { const bag: Bag<number> = value; return `${bag.other}`; }
  return value.held;
}
export function neither(value: Box<string> | Plain<string>): unknown {
  if ("extra" in value) { return value.extra; }
  return value.extra;
}
const KEY = "held";
export function constant<T>(value: Box<T> | Plain<T>): T {
  return KEY in value ? value.held : value.next();
}
export function asynchronous<T>(value: AsyncIterable<T> | Iterable<T>): boolean {
  if (Symbol.asyncIterator in value) { const slow: AsyncIterable<T> = value; return slow === value; }
  const fast: Iterable<T> = value;
  return fast === value;
}
