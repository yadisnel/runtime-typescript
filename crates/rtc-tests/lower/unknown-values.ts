// A value of type `unknown` holds any other, and a guard takes it out.
class Point {
  constructor(readonly x: number) {}
}

function kind(value: unknown): string {
  return typeof value;
}

function shown(value: unknown): string {
  if (typeof value === "string") {
    return `text ${value}`;
  }
  if (typeof value === "number") {
    return `number ${value + 1}`;
  }
  if (typeof value === "boolean") {
    return value ? "yes" : "no";
  }
  if (value instanceof Point) {
    return `point ${value.x}`;
  }
  if (value === null) {
    return "null";
  }
  return value === undefined ? "undefined" : "object";
}

function truth(value: unknown): string {
  return value ? "1" : "0";
}

const twice = (value: number): number => value * 2;

const holder: { value: unknown } = { value: 1 };

function given(run: () => unknown): string {
  return shown(run());
}

function same(value: unknown, other: string | number): boolean {
  return value === other;
}

function thrown(run: () => void): string {
  try {
    run();
    return "nothing";
  } catch (error) {
    return typeof error;
  }
}

function again(value: unknown): void {
  throw value;
}

export function run(): string {
  const point = new Point(4);
  const values: unknown[] = ["a", 2, true, false, point, null, undefined, [1, 2], { a: 1 }, 5n, twice, "", 0, 0n];
  let out = "";
  for (const value of values) {
    out += `${kind(value)} ${truth(value)}, `;
  }
  out += "\n";
  for (const value of values) {
    if (typeof value !== "bigint" && typeof value !== "function") {
      out += `${shown(value)}, `;
    }
  }
  const either: string | Point | undefined = values.length > 3 ? point : undefined;
  const copy: unknown = either;
  holder.value = "kept";
  out += `\n${shown(copy)} ${shown(holder.value)} ${given(() => 3)} ${given(() => {})} ${given(() => point)}`;
  out += `\n${same(2, 2)} ${same("2", 2)} ${same("b", "b")} ${same(point, 1)} ${copy === point} ${5n === 5n}`;
  out += `\n${thrown(() => again(new RangeError("kept")))} ${thrown(() => again(point))}`;
  return out;
}
