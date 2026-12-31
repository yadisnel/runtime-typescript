// A literal list goes for an `Iterable` whose elements have optional properties, with a `{}` among them.
interface Row {
  a?: number;
}

function sum(rows: Iterable<Row | null>): number {
  let total = 0;
  for (const row of rows) {
    total += row?.a ?? 10;
  }
  return total;
}

function listed<T>(rows: Iterable<T>): T[] {
  return [...rows];
}

function firstOf<T extends object>(rows: readonly T[]): T | undefined {
  return rows[1];
}

function named<T extends { id: number }>(table: { rows: T[] }): T[] {
  return table.rows;
}

export function run(): string {
  const set = new Set<Row>([{ a: 1 }, {}]);
  const some = new Set<Row | null>([{}, null, { a: 2 }]);
  const inferred = new Set([{ a: 3 }, {}]);
  const map = new Map<string, Row>([["x", {}], ["y", { a: 4 }]]);
  const rows: Iterable<Row> = [{}, { a: 5 }];
  return [
    sum([{ a: 1 }, {}]),
    sum(set),
    sum(some),
    sum(inferred),
    sum(map.values()),
    sum(rows),
    sum(listed([{ a: 6 }, {}])),
    listed([{ a: 7 }, {}])[1]?.a ?? "none",
    firstOf([{ a: 1, b: "x" }, { a: 8 }])?.b ?? "none",
    named({ rows: [{ id: 1, x: 9 }, { id: 2 }] }).map((row) => `${row.id}:${row.x}`).join("/"),
    [...set].map((row) => Object.keys(row).length).join(),
  ].join();
}
