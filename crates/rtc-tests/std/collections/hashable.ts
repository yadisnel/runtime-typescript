import { HashMap, HashSet } from "rt:collections";

type Point = { x: number; y: number };

/** Whether a map finds the value of `one` with `other`. */
function finds<K>(one: K, other: K): boolean {
  const map = new HashMap<K, number>();
  map.set(one, 1);
  return map.get(other) === 1;
}

function primitives(): string {
  const mixed = new HashSet<string | number | boolean | bigint | null | undefined>();
  for (const value of ["1", 1, 1n, true, null, undefined, "", 0, 0n, false, NaN, NaN, -0, "1", 1n, null]) {
    mixed.add(value);
  }
  const large = new HashSet<i64>();
  for (let i: i64 = 0; i < 100; i += 1) {
    large.add(9007199254740992 + i);
  }
  return `${mixed.size} ${large.size} ${finds(NaN, NaN)} ${finds(0, -0)} ${finds("a", "b")}`;
}

/** NaN and -0 are the same keys in a part as alone. */
function parts(): string {
  return [
    finds<Point>({ x: 1, y: 2 }, { x: 1, y: 2 }),
    finds<Point>({ x: 1, y: 2 }, { x: 2, y: 1 }),
    finds<Point>({ x: NaN, y: -0 }, { x: NaN, y: 0 }),
    finds<[number, number]>([NaN, 0], [NaN, -0]),
    finds<[string, Point]>(["a", { x: 1, y: NaN }], ["a", { x: 1, y: NaN }]),
    finds<[string, Point]>(["a", { x: 1, y: 2 }], ["a", { x: 1, y: 3 }]),
  ].join(" ");
}

export function run(): string {
  return `${primitives()}\n${parts()}`;
}
