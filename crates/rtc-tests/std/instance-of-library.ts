// `instanceof` of the constructors of the library that are no class of `std/` (007 FR-003).
type Any = string | number | number[] | [number, string] | (() => number) | { x: number } | Promise<number> | null;

function kinds(value: unknown): string {
  const found: string[] = [];
  if (value instanceof Array) {
    found.push(`Array of ${value.length}`);
  }
  if (value instanceof Promise) {
    found.push("Promise");
  }
  if (value instanceof Object) {
    found.push("Object");
  }
  return found.join(" ") || "none";
}

function known(value: Any): string {
  return [
    typeof value === "object" && value instanceof Array,
    typeof value === "object" && value instanceof Promise,
    typeof value === "function" && value instanceof Object,
    typeof value === "object" && value instanceof Object,
  ].map((is) => is ? "1" : "0").join("");
}

function sized(values: Iterable<number>): string {
  const listed = Array.isArray(values) ? values.length : -1;
  return values instanceof Array ? `list ${values.length} ${values[0]} ${listed}` : `other ${listed}`;
}

export function run(): string {
  const values: Any[] = ["a", 1, [1, 2], [1, "b"], () => 1, { x: 1 }, Promise.resolve(1), null];
  return [
    ...values.map((value) => `${known(value)} ${kinds(value)}`),
    kinds(undefined),
    kinds(new Map([[1, 2]])),
    kinds(new Error("no")),
    sized([1, 2, 3]),
    sized(new Set([1])),
  ].join("\n");
}
