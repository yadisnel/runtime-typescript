// The keys of a list, whose type tells it or not: an index, a member of every array, and names that are neither.
function keys(value: object): string {
  const words = ["cause" in value, "length" in value, "push" in value, "toString" in value];
  return [...words, "0" in value, "1" in value, "01" in value, "-1" in value, "1.5" in value].join();
}

function keysOf(value: readonly number[]): string {
  return ["cause" in value, "length" in value, "0" in value, "1" in value, "01" in value].join();
}

export function run(): string {
  return [keys([7]), keys(["a", "b"]), keys([]), keys({ cause: 1 }), keysOf([7]), keysOf([])].join("\n");
}
