// Resolved into a promise stored beyond the request, or that nothing waits for.
interface Row {
  id: number;
}
const pending: Promise<Row>[] = [];
async function load(id: number): Promise<Row> {
  return { id };
}
async function audit(row: Row): Promise<void> {
  const line = { row };
  await write(line);
}
async function write(line: { row: Row }): Promise<void> {
  console.log(line.row.id);
}
// The server calls it for each request.
export function fetch(): number {
  pending.push(load(1));
  const row = { id: 2 };
  void audit(row);
  return pending.length;
}
