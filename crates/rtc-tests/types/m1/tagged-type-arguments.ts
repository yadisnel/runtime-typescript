// The type arguments a tagged template writes, as those of a call.
declare const sql: { <Row = void>(strings: TemplateStringsArray, ...values: number[]): Row[]; id(name: string): string };
interface User { id: number }
export const a: string = sql<User>`a ${1}`;
export const b: string = sql`a`;
export const c: User[] = sql<User>`a ${"x"}`;
declare function pair<A, B>(s: TemplateStringsArray, a: A, b: B): [A, B];
export const d: [string, string] = pair<number, string>`${1}${"a"}`;
export const e = pair<number>`${1}${"a"}`;
export const f = pair<number, string>`${1}${2}`;
declare function named<T extends { name: string }>(s: TemplateStringsArray): T;
export const g = named<User>`a`;
declare function plain(s: TemplateStringsArray): string;
export const h = plain<number>`a`;
declare function many<T>(s: TemplateStringsArray, a: T): T;
declare function many<T>(s: TemplateStringsArray, a: T, b: T): T[];
export const i = many<number>`${1}`;
