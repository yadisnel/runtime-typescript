// The properties come out in their declaration order through the types that change an object type.

interface Row {
  zone: string;
  name: string;
  id: number;
  at?: number;
}

interface Box<T> {
  value: T;
  kind: string;
  a: T;
}

class Point {
  y: number;
  x: number;

  constructor(y: number, x: number) {
    this.y = y;
    this.x = x;
  }
}

function boxed<T>(value: T): Box<T> {
  return { value, kind: "box", a: value };
}

function rest(row: Row): string {
  const { name, ...others } = row;
  return `${name} ${JSON.stringify(others)}`;
}

export function run(): string {
  const row: Row = { zone: "z", name: "n", id: 1, at: 2 };
  const partial: Partial<Row> = { zone: "z", id: 1 };
  const required: Required<Row> = { zone: "z", name: "n", id: 1, at: 2 };
  const frozen: Readonly<Row> = { zone: "z", name: "n", id: 1 };
  const picked: Pick<Row, "zone" | "id" | "name"> = { zone: "z", name: "n", id: 1 };
  const omitted: Omit<Row, "at"> = { zone: "z", name: "n", id: 1 };
  const joined: { z: number; b: number } & { y: number; a: number } = { z: 1, b: 2, y: 3, a: 4 };
  const { y, ...left } = new Point(1, 2);
  return [
    rest(row),
    JSON.stringify(partial),
    JSON.stringify(required),
    JSON.stringify(frozen),
    JSON.stringify(picked),
    JSON.stringify(omitted),
    JSON.stringify(joined),
    JSON.stringify(boxed(1)),
    JSON.stringify(boxed(row)),
    JSON.stringify({ ...row, more: true }),
    `${y} ${JSON.stringify(left)} ${JSON.stringify({ ...new Point(3, 4), w: 5 })}`,
  ].join("\n");
}
