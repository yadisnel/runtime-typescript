// Overloads with rest parameters, in the overloads, in the implementation or in both.
type Shown = string | number | boolean | undefined;
const lines: string[] = [];

function show(...values: Shown[]): void {
  lines.push(values.map((value) => `${value}`).join(" "));
}

function sum(...values: number[]): number;
function sum(label: string, ...values: number[]): string;
function sum(first?: string | number, ...others: number[]): string | number {
  let total = typeof first === "number" ? first : 0;
  for (const value of others) total += value;
  return typeof first === "string" ? `${first}=${total}` : total;
}

function count(): number;
function count(a: string): number;
function count(a: string, b: number): number;
function count(...all: (string | number)[]): number {
  return all.length;
}

function listed(separator: string, ...names: string[]): string;
function listed(count: number, ...sizes: number[]): number;
function listed(...all: (string | number)[]): string | number {
  const [first, ...others] = all;
  return typeof first === "string" ? others.join(first) : others.length + (first ?? 0);
}

function pair(...both: [string, number]): string;
function pair(...both: [number]): number;
function pair(first: string | number, second?: number): string | number {
  return typeof first === "string" ? `${first}${second ?? 1}` : first;
}

export function run(): string {
  show(sum(), sum(1, 2, 3), sum("total", 4, 5), sum("none").length);
  show(count(), count("a"), count("a", 1));
  show(listed("-", "a", "b", "c").length, listed(10, 1, 2) / 2);
  const more = [7, 8, 9];
  show(sum(...more), sum("spread", ...more), listed(0, ...more));
  show(pair("ab", 2), pair(6) + 1);
  return lines.join(" | ");
}
