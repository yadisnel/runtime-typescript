// A tagged template chooses a signature among those of its tag, as a call does.
declare function tag(texts: TemplateStringsArray, value: number): number;
declare function tag(texts: TemplateStringsArray, first: string, second: string): string;
export const one: number = tag`a${1}`;
export const two: string = tag`a${"x"}b${"y"}`;
export const wrongResult: string = tag`a${1}`;
export const wrongPart = tag`a${true}`;
export const tooFew = tag`a`;
export const tooMany = tag`a${1}b${2}c${3}`;
interface Sql {
  (texts: TemplateStringsArray, ...values: (string | number)[]): string[];
  <T>(texts: TemplateStringsArray, ...values: T[]): T[];
}
declare const sql: Sql;
export const rows: string[] = sql`select ${1}`;
export const flags: boolean[] = sql`select ${true}`;
export const typed: Date[] = sql<Date>`select ${new Date()}`;
declare function gap(texts: TemplateStringsArray): string;
declare function gap(texts: TemplateStringsArray, first: number, second: number): string;
export const between = gap`x${1}`;
declare function count(): string;
declare function count(first: number, second: number): string;
export const middle = count(1);
declare function single(texts: TemplateStringsArray, first: string): string;
export const absent = single`x`;
declare function pick(texts: TemplateStringsArray, value: number): number;
declare function pick(texts: TemplateStringsArray, value: (text: string) => string): string;
export const picked: string = pick`a${(text) => text.trim()}`;
export const nothing = pick`a${true}`;
