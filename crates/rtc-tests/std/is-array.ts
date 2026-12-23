// `Array.isArray` where the type of the value has an array and something else that may be one.

function sizes(value: string[][] | object): string {
  if (!Array.isArray(value)) {
    return "no array";
  }
  const seen: string[] = [];
  for (const element of value) {
    seen.push(Array.isArray(element) ? `${element.length}` : typeof element);
  }
  return seen.join();
}

function first(value: string[] | Iterable<number>): string {
  return Array.isArray(value) ? value[0] ?? "none" : "no array";
}

function isArray(value: Iterable<number> | undefined): boolean {
  return Array.isArray(value);
}

function length(value: string[] | { length: number }): number {
  return Array.isArray(value) ? value.length : -value.length;
}

export function run(): string {
  const pairs: [string, string][] = [["a", "1"], ["b", "x y"]];
  return [
    sizes(pairs),
    sizes([["a", "1"], ["b"]]),
    sizes([1, "a"]),
    sizes({ a: 1 }),
    first(["a"]),
    first([]),
    first(new Set([1])),
    `${isArray([1])} ${isArray(new Set([1]))} ${isArray(undefined)}`,
    `${length(["a", "b"])} ${length({ length: 3 })}`,
  ].join("\n");
}
