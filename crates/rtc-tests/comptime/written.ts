// The type lets a read-only result be given where one that can be written is asked for: it is a copy, not the constant.
interface Point {
  x: number;
}

const BASE = { step: 2, names: ["a", "b"] } as const;
const start = comptime(() => ({ x: 1, list: [{ x: BASE.step }] }));

function move(point: Point): void {
  point.x += BASE.step;
}

function each(): { readonly x: number } {
  return comptime(() => ({ x: 10 }));
}

export function run(): string {
  move(start);
  start.list.forEach((point) => move(point));
  const [one, other] = [each(), each()];
  move(one);
  return `${start.x} ${start.list[0]?.x} ${one.x} ${other.x} ${BASE.names.join("")}`;
}
