// The optional elements and the rest element of a tuple type.
type Entry = [name: string, age?: number];
type Row = [string, ...number[]];

export const one: Entry = ["a"];
export const two: Entry = ["a", 1];
export const none: Entry = [];
export const three: Entry = ["a", 1, 2];
export const wrong: Entry = ["a", "b"];
export const short: Row = ["a"];
export const long: Row = ["a", 1, 2, 3];
export const mixed: Row = ["a", 1, "b"];
export const empty: Row = [];

export function read(entry: Entry, row: Row): number {
  const [name, age] = entry;
  const [, ...rest] = row;
  const total: number = rest.length + name.length;
  const known: number = age;
  const first: number | undefined = row[1];
  const past = entry[2];
  const count: 1 | 2 = entry.length;
  const fixed: 1 = entry.length;
  return total + known + (first ?? 0) + (past ?? 0) + count + fixed;
}

declare const fixed: [string, number];
declare const only: [string];
declare const numbers: number[];
declare const maybe: [string, number?];
export const fromFixed: Entry = fixed;
export const fromOnly: Row = only;
export const toFixed: [string, number] = maybe;
export const toArray: (string | number)[] = maybe;
export const toRow: Row = maybe;
export const open: [...number[]] = numbers;
export const optional: [number?, ...number[]] = numbers;
export const required: [number, ...number[]] = numbers;
export const frozen: readonly [string, number?] = maybe;

type Arguments = Parameters<(a: string, b?: number, ...c: boolean[]) => void>;
export const given: Arguments = ["a", 1, true, false];
export const wrongly: Arguments = ["a", 1, 2];
