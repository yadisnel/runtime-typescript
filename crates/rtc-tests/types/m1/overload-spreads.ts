// Calls of functions with overloads that spread arguments.
function sum(...values: number[]): number;
function sum(label: string, ...values: number[]): string;
function sum(...all: (string | number)[]): string | number {
  return all.length;
}
function pair(name: string, count: number): string;
function pair(count: number): number;
function pair(first: string | number, count?: number): string | number {
  return count ?? first;
}
function firsts<T>(...lists: T[]): T[];
function firsts<T>(label: string, count: number, ...lists: T[]): T;
function firsts(...all: unknown[]): unknown {
  return all;
}

declare const numbers: number[];
declare const words: string[];
declare const both: [string, number];
declare const three: [string, number, number];

const a: number = sum(...numbers);
const b: string = sum("x", ...numbers);
const c: number = sum(1, ...numbers, 2);
const d: string = pair(...both);
const e: string = sum(...both);
const f: string[] = firsts(...words);
const g: string = pair(...["a", 1]);

sum(...words);
sum("x", ...words);
pair(...numbers);
pair(...three);
pair("a", ...both);
pair(...[true]);
export const all = [a, b, c, d, e, f, g];
