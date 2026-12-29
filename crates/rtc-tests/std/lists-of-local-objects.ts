// The lists that the library makes of objects that live as long as the request, also when the program sees the list as
// an object or as `unknown`.

interface Point {
  x: number;
  label: string;
}

interface Open {
  slice(from?: number): unknown[];
}

interface Points {
  readonly length: number;
  slice(from?: number): Point[];
  filter(keep: (point: Point) => boolean): Point[];
  concat(...more: Point[]): Point[];
}

function made(count: number): Point[] {
  const points: Point[] = [];
  for (let x = 0; x < count; x += 1) {
    points.push({ x, label: `p${x}` });
  }
  return points;
}

function shown(points: readonly Point[]): string {
  return points.map((point) => `${point.label}=${point.x}`).join(",");
}

function lastOf(value: unknown): unknown {
  const open: Open | undefined = Array.isArray(value) ? value : undefined;
  return open?.slice(1)[0];
}

function first(value: unknown): string {
  if (Array.isArray(value)) {
    const [one, other]: unknown[] = value;
    return `${JSON.stringify(one)} ${JSON.stringify(other)}`;
  }
  return "none";
}

export function run(): string {
  const points = made(3);
  const seen: Points = points;
  const lines = [
    shown(seen.slice(1)),
    shown(seen.filter((point) => point.x !== 1)),
    shown(seen.concat({ x: 9, label: "p9" })),
    JSON.stringify(lastOf(points)),
    first(points),
    first([{ x: points[0] }, points[1]]),
    Object.keys(points).join(),
    Object.values({ a: points[0], b: points[1] }).map((point) => point?.label).join(),
    Object.entries({ a: { deep: points } }).map(([name, { deep }]) => `${name}${deep.length}`).join(),
  ];
  return lines.join("\n");
}
