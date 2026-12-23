// A literal with `as` is made as the type asks, and one in a variable is seen as another type with optional properties.
type Entry = [string, { n?: number }];
function shown(values: { n?: number }[]): string {
  let text = "";
  for (const { n } of values) text += `${n},`;
  return text;
}
export function run(): string {
  const entries = [["a", { n: 1 }], ["b", {}]] as Entry[];
  let total = 0;
  for (const [key, { n = 10 }] of entries) total += n + key.length;
  const pair = ["c", {}] as Entry;
  const nested = { x: {} } as { x: { n?: number } };
  nested.x.n = 5;
  pair[1].n = 6;
  const inferred = [{ n: 1 }, {}];
  const seen: { n?: number }[] = inferred;
  return `${total} ${pair[1].n} ${nested.x.n} ${shown([{}] as { n?: number }[])} ${shown(seen)}`;
}
