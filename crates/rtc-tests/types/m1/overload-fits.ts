// The implementation answers the calls of each overload; the first one it does not is reported.
class Box<V> { value?: V; }
function pick<T>(...values: T[]): Box<T>;
function pick<T>(...values: T[]): Box<T> { return { value: values[0]! }; }
function pair(a: string): string;
function pair(a: number): boolean;
function pair(a: object): bigint;
function pair(a: string | number | object): string { return String(a); }
function more(): void;
function more(a: string): void { a.length; }
function any(...all: number[]): number;
function any(a: string, b: string): number { return a.length + b.length; }
class Maker {
  make(a: string): string; make(a: number): number; make(a: string | number): string { return String(a); }
  static of(): void; static of(a: string): void { a.length; }
}
export { pick, pair, more, any, Maker };
