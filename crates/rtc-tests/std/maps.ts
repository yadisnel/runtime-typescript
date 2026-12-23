// `Map` keeps the order in which its keys were added, and compares them with SameValueZero (019 FR-005).
const lines: string[] = [];

function note(...values: (string | number | boolean | undefined)[]): void {
  lines.push(values.map((value) => `${value}`).join(" "));
}

const ages = new Map<string, number>();
note(ages.size, ages.get("ana"), ages.has("ana"));
ages.set("ana", 31).set("eva", 28).set("ana", 32);
note(ages.size, ages.get("ana"), ages.get("eva"), ages.has("leo"));
for (const [name, age] of ages) {
  note(name, age);
}
note(ages.delete("ana"), ages.delete("ana"), ages.size, ages.get("ana"));
ages.set("ana", 1);
ages.forEach((age, name, map) => note(name, age, map.size));
ages.clear();
note(ages.size, ages.has("eva"));

const numbers = new Map([
  [0, "zero"],
  [NaN, "none"],
]);
note(numbers.get(-0), numbers.get(NaN), numbers.size);
numbers.set(-0, "minus");
for (const key of numbers.keys()) {
  note(Object.is(key, 0), Object.is(key, NaN));
}

const many = new Map<number, number>();
for (let i = 0; i < 1000; i += 1) {
  many.set(i, i * i);
}
for (let i = 0; i < 1000; i += 3) {
  many.delete(i);
}
let sum = 0;
for (const value of many.values()) {
  sum += value;
}
note(many.size, sum, many.get(998), many.get(999), many.get(500));

const mixed = new Map<string | number | boolean | null | undefined | bigint, string>();
mixed.set("1", "text").set(1, "number").set(true, "yes").set(null, "null").set(undefined, "undefined");
mixed.set(1n, "bigint").set(123456789012345678901234567890n, "large");
note(mixed.size, mixed.get("1"), mixed.get(1), mixed.get(true), mixed.get(false));
note(mixed.get(null), mixed.get(undefined), mixed.get(1n));
note(mixed.get(123456789012345678901234567889n + 1n));

class Point {
  constructor(
    readonly x: number,
    readonly y: number,
  ) {}
}
const origin = new Point(0, 0);
const names = new Map<Point, string>([[origin, "origin"]]);
note(names.get(origin), names.get(new Point(0, 0)));

// Keys added or removed on the way.
const growing = new Map<number, string>([
  [1, "a"],
  [2, "b"],
  [3, "c"],
]);
let isFirst = true;
for (const [key, letter] of growing) {
  note(key, letter);
  if (isFirst) {
    isFirst = false;
    growing.delete(2);
    growing.set(4, "d");
    growing.delete(1);
    growing.set(1, "again");
  }
}
const copy: Map<number, string> = new Map(growing);
growing.clear();
note(copy.size, growing.size, copy instanceof Map, copy[Symbol.toStringTag]);
note(Array.from(copy.keys()).join(), Array.from(copy.values()).join());

const groups = Map.groupBy([1, 2, 3, 4, 5], (value) => (value % 2 === 0 ? "even" : "odd"));
note(groups.get("odd")?.join(), groups.get("even")?.join());

export function run(): string {
  return lines.join("\n");
}
