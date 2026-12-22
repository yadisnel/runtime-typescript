// @filename: entries.ts
export type Name = string | undefined;

export type Entry = [number | boolean, string] | [Name, number] | number;

export function show(entry: Entry): string {
  return typeof entry === "number" ? `only ${entry}` : "a tuple";
}

export function named(pair: [Name, number] | string): string {
  return typeof pair === "string" ? pair : `${pair[0]} ${pair[1]}`;
}
// @filename: main.ts
import { named, show } from "./entries";

function last(values: (number | string)[]): number | string | undefined {
  return values[values.length - 1];
}

export function run(): string {
  const pair: [string | undefined, number] = ["a", 1];
  const entry: [number | boolean, string] = [true, "b"];
  return `${show(entry)} ${show(pair)} ${show(3)} ${named(pair)} ${named("c")} ${last([1, "z"])}`;
}
