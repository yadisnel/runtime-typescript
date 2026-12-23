// Read and written through accessors, which are calls.
interface Row {
  n: number;
}
const kept: Row[] = [];
class Box {
  #row: Row = { n: 0 };
  get row(): Row {
    return this.#row;
  }
  set row(value: Row) {
    kept.push(value);
    this.#row = { n: value.n };
  }
}
// The server calls it for each request.
export function fetch(): number {
  const box = new Box();
  box.row = { n: 1 };
  const view = {
    get last(): Row {
      const made = { n: 2 };
      kept.push(made);
      return made;
    },
  };
  return box.row.n + view.last.n;
}
