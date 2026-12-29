// The length of a value that a condition leaves as a list or as an object that has one.
function one(value: unknown): number {
  return Array.isArray(value) ? value.length : -1;
}
function two(value: unknown): number {
  return typeof value === "string" || Array.isArray(value) ? value.length : -1;
}
function three(value: unknown): number {
  return Array.isArray(value) || value instanceof Uint8Array ? value.length : -1;
}
export function run(): string {
  const a: string[] = ["x", "y"];
  return `${one(a)} ${two(a)} ${three(a)} ${three(new Uint8Array(4))}`;
}
