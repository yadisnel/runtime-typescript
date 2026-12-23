// @throws: rt_property_type_fail: n
// The second literal is made without `n`, so it has no room for the number written through the other type.
export function run(): string {
  const inferred = [{ n: 1 }, {}];
  const seen: { n?: number }[] = inferred;
  seen[0]!.n = 2;
  const held = `${inferred[0]!.n}`;
  seen[1]!.n = 5;
  return held;
}
