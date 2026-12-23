// Stored into a field of an object: the value lives as long as the object.
class Holder {
  held: { n: number } | undefined = undefined;
  keep(value: { n: number }): void {
    this.held = value;
  }
}
const shared = new Holder();
// The server calls it for each request.
export function fetch(): number {
  const own = new Holder();
  own.keep({ n: 1 });
  shared.held = { n: 2 };
  const inner = { n: 3 };
  const outer = { inner };
  shared.held = outer.inner;
  return own.held === undefined ? 0 : 1;
}
