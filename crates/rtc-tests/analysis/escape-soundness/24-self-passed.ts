// Functions that get themselves as an argument and call it: what the inner calls give also counts.
interface Item {
  n: number;
}
interface Step {
  (next: Step, item: Item): number;
}
const kept: Item[] = [];
// The server calls it for each request.
export function fetch(): number {
  const read: Step = (next, item) => (item.n > 3 ? item.n : next(next, { n: item.n + 1 }));
  const keep: Step = (next, item) => {
    kept.push(item);
    return item.n > 3 ? item.n : next(next, { n: item.n + 1 });
  };
  return read(read, { n: 0 }) + keep(keep, { n: 0 });
}
