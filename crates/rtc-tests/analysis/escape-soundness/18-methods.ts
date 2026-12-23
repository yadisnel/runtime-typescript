// Called through an interface: every class that fits it may get the argument.
interface Sink {
  put(row: { n: number }): void;
}
class Printer implements Sink {
  put(row: { n: number }): void {
    console.log(row.n);
  }
}
class Keeper implements Sink {
  #rows: { n: number }[] = [];
  put(row: { n: number }): void {
    this.#rows.push(row);
  }
}
const sinks: Sink[] = [new Printer(), new Keeper()];
const printer = new Printer();
// The server calls it for each request.
export function fetch(): number {
  for (const sink of sinks) {
    sink.put({ n: 1 });
  }
  printer.put({ n: 2 });
  return sinks.length;
}
