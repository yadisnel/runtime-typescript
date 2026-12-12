function* loose() {
  yield;
}
function* maybe(): Generator<number | undefined, void, unknown> {
  yield;
}
abstract class Sized {
  abstract get size();
}
class Fields {
  base = 1;
  copy = this["base"];
  get choice(): number {
    if (this.base > 0) {
      this.base = 2;
    }
    return this.base;
  }
  get attempt(): number {
    try {
      this.base = 3;
    } catch {
      return 4;
    }
    return this.base;
  }
}
declare const value: string | null | undefined;
if (value != null) {
  const set: string = value;
}
if (value == undefined) {
  const unset: null | undefined = value;
}
function pair(first: number, second: number): number {
  return first + second;
}
declare const numbers: number[];
declare const texts: string[];
function collect(...values: number[]): number {
  return values.length;
}
const fromNumbers = pair(...numbers);
const fromTexts = collect(...texts);
interface Shape<T> {
  area(): T;
}
class Square implements Shape<number> {
  area(): string {
    return "big";
  }
}
type Event = { value: number; kind: "a" } | { value: string; kind: "b" };
const event: Event = { value: 1, kind: "c" };
export { loose, maybe, Sized, Fields, fromNumbers, fromTexts, Square, event };
