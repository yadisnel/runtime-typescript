// A promise made by hand: what its functions hold keeps it, and what settles it lives as long as it does.
interface Row {
  n: number;
}
function later(): Promise<Row> {
  return new Promise((resolve) => {
    setTimeout(() => resolve({ n: 1 }), 5);
  });
}
function now(): Promise<Row> {
  return new Promise((resolve) => resolve({ n: 2 }));
}
// The server calls it for each request.
export async function fetch(): Promise<number> {
  const a = await later();
  const b = await now();
  return a.n + b.n;
}
