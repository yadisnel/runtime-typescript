function id<T>(value: T): T {
  const copy: T = value;
  return copy;
}
const when: Date = new Date();
const text: string = JSON.stringify({ a: 1 });
const table: Map<string, number> = new Map();
let later: Promise<number> | undefined;
const missing: Missing = 1;
type Pair<A> = { first: A; second: Unknown };
export { id, when, text, table, later, missing };
export type { Pair };
