interface Point {
  x: number;
}
interface Point {
  y: number;
}
const point: Point = { x: 1, y: 2 };
const missing: Point = { x: 1 };
const extra: Point = { x: 1, y: 2, z: 3 };
interface Named {
  name: string;
}
interface Counted {
  name: number;
}
interface Both extends Named {}
interface Both extends Counted {}
interface Clash {
  value: string;
}
interface Clash {
  value: number;
}
interface Parse {
  read(text: string): string;
}
interface Parse {
  read(text: number): number;
}
declare const parse: Parse;
const fromNumber: number = parse.read(1);
const fromText: string = parse.read("a");
const wrong = parse.read(true);
interface Pair<T> {
  join(left: T, right: T): string;
}
interface Pair<T> {
  join<W>(left: W, right: W): W;
}
declare const pair: Pair<boolean>;
const joined: number = pair.join(1, 2);
interface Overloaded<T> {
  pick<W>(left: W, right: W): W;
  pick(left: T): string;
}
declare const overloaded: Overloaded<boolean>;
const picked: number = overloaded.pick(1, 2);
const named: string = overloaded.pick(true);
const neither = overloaded.pick("a");
export { point, missing, extra, fromNumber, fromText, wrong, joined, picked, named, neither };
export type { Both, Clash };
