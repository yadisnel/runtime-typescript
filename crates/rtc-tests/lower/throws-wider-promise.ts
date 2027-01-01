// @throws: rt_property_type_fail: 
// A field gets, through an alias of a wider type, an instance of a class whose `next` gives no promise: the call throws.
interface Box {
  n: number;
}
interface Source {
  next(): Promise<Box>;
}
class Waits {
  next(): Promise<Box> {
    return Promise.resolve({ n: 1 });
  }
}
class Now {
  extra = 7;
  next(): Box {
    return { n: this.extra };
  }
}
function widen(of: { source: Source | Now }, source: Now): void {
  of.source = source;
}

export function run(): string {
  const wide: { source: Source } = { source: new Waits() };
  widen(wide, new Now());
  void wide.source.next();
  return "gives";
}
