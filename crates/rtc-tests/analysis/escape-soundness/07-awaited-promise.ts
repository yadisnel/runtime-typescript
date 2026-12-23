// Resolved into a promise awaited only within the request.
interface Row {
  id: number;
}
async function load(id: number): Promise<Row> {
  const row = { id };
  await pause();
  return row;
}
async function pause(): Promise<void> {}
// The server calls it for each request.
export async function fetch(): Promise<number> {
  const first = await load(1);
  return first.id;
}
