// Two instances of a class whose arrays hold their elements in other ways: an object that is seen as the other one
// throws when the call moves such an array.
class Box<T> {
  private items: T[] = [];
  add(...v: T[]): void { for (const x of v) this.items.push(x); }
  take(v: T[]): void { this.items = v; }
  all(): T[] { return this.items; }
}
function attempt(f: () => string): string {
  try { return f(); } catch { return "thrown"; }
}
function isFull(b: Box<number> | Box<number | undefined>): b is Box<number> { return true; }
export function run(): string {
  const holes = new Box<number | undefined>();
  holes.add(7);
  const numbers = new Box<number>();
  numbers.take([5]);
  const some: Box<number> | Box<number | undefined> = holes;
  const wide: Box<number | undefined> = numbers;
  return [
    numbers.all().join("-"), `${holes.all().length}`,
    attempt(() => isFull(some) ? some.all().join("+") : ""),
    attempt(() => `${wide.all().length}`),
    attempt(() => { wide.take([undefined]); return "ok"; }),
  ].join(" ");
}
