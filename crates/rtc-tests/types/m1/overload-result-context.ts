// What the context expects of the result of a call with overloads tells its arguments what they are.
interface Field {
  name: string;
  number: number;
}
declare const fields: Field[];

const byNumber: Map<number, Field> = new Map(fields.map((field) => [field.number, field]));
const read: ReadonlyMap<number, Field> = new Map(fields.map((field) => [field.number, field]));
const given = new Map<number, Field>(fields.map((field) => [field.number, field]));
const ranges: ReadonlyMap<string, readonly [bigint, bigint]> = new Map([["a", [1n, 2n]]]);
const letters: Map<string, "a" | "b"> = new Map([["x", "a"]]);
const chosen: Set<"a" | "b"> = new Set(["a"]);
const pairs: Iterable<readonly [number, Field]> = fields.map((field) => [field.number, field]);
const wrong: Map<string, "a" | "b"> = new Map([["x", "c"]]);
const swapped: Map<string, Field> = new Map(fields.map((field) => [field.number, field]));

export const all = [byNumber, read, given, ranges, letters, chosen, pairs, wrong, swapped];
