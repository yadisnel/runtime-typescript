// Held by a generator: its state, its arguments and what it yields live as long as its object.
interface Row {
  n: number;
}
const open: Generator<Row, void, unknown>[] = [];
function* rows(from: Row): Generator<Row, void, unknown> {
  const local = { n: 1 };
  yield from;
  yield { n: local.n };
}
function* own(from: Row): Generator<Row, void, unknown> {
  yield { n: from.n };
}
// The server calls it for each request.
export function fetch(): number {
  open.push(rows({ n: 2 }));
  let sum = 0;
  for (const row of own({ n: 3 })) {
    sum += row.n;
  }
  return sum;
}
