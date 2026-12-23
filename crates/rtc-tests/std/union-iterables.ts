// `[Symbol.iterator]()` of a union of lists and of collections of several types.
type Many = number[] | Set<number> | Set<string>;
function first(values: Many): string {
  const iterator = values[Symbol.iterator]();
  const { done, value } = iterator.next();
  return done ? "none" : `${value}`;
}
function all(values: Many): string {
  let text = "";
  for (const value of values) text += `<${value}>`;
  return text;
}
export function run(): string {
  const every: Many[] = [[1, 2], new Set([3, 4]), new Set(["a", "b"]), []];
  return every.map((values) => `${first(values)} ${all(values)}`).join("\n");
}
