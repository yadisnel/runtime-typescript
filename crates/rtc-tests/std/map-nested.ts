// A literal of an overloaded constructor that holds another one: each has its own type arguments.
function sizes(nested: Map<string, Map<string, number>>): string {
  return [...nested.values()].map((inner) => inner.size).join(" ");
}

export function run(): string {
  const plain = new Map([["n", new Map([["m", 1]])]]);
  const annotated: Map<string, Map<string, Set<number>>> = new Map([["n", new Map([["m", new Set([1, 2])]])]]);
  const two = new Map([["a", new Map([["x", 1], ["y", 2]])], ["b", new Map([["z", 3]])]]);
  const inner = annotated.get("n")?.get("m");
  return `${sizes(plain)}|${sizes(two)}|${inner?.has(2)} ${inner?.size}|${two.get("a")?.get("y")}`;
}
