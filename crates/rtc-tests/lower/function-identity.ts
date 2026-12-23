// @filename: shared.ts
// A function read as a value in several modules is one function.
export function named(event: string): void {
  void event;
}
export class Counter {
  static zero(): number {
    return 0;
  }
  next(): number {
    return 1;
  }
}
export const own = named;
export const [method, fixed] = [new Counter().next, Counter.zero];
// @filename: main.ts
import { Counter, fixed, method, named, own } from "./shared.ts";

type Listener = (event: string) => void;
const none = (): void => {};
const same = (one: Listener, other: Listener): boolean => one === other;
const inner = (count: number): (() => number) => () => count;

export function run(): string {
  const [one, other] = [inner(1), inner(1)];
  const values: (Listener | string)[] = [named, "named"];
  return [
    same(named, own),
    same(none, none),
    same(none, named),
    one === one,
    one === other,
    method === new Counter().next,
    fixed === Counter.zero,
    values[0] === own,
    values[1] === own,
  ].join(" ");
}
