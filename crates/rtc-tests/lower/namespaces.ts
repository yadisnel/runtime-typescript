// @filename: lib.ts
export let count = 1;
export function next(): number {
  count += 1;
  return count;
}
// @filename: main.ts
import * as lib from "./lib";

function order(): string {
  let log = "";
  const mark = (name: string, value: number): number => {
    log += name;
    return value;
  };
  const items = [1, 2];
  items[mark("i", 0)] = mark("v", 5);
  const target: { a: number[] } = { a: [0] };
  [target.a[mark("t", 0)] = mark("d", 7)] = [undefined, mark("s", 1)];
  return `${log} ${items[0]} ${target.a[0]}`;
}

function shared(): string {
  let seen = 0;
  let last = 0;
  const read = (): string => `${seen}/${last}`;
  [seen] = [3];
  for (last of [4, 5]) {
    seen += last;
  }
  return read();
}

export function run(): string {
  const before = lib.count;
  const call = lib.next;
  return `${before} ${lib.next()} ${call()} ${lib.count};${order()};${shared()}`;
}
