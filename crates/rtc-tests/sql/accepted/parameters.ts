import { database, sql, transaction } from "rt:sql";

type User = { id: number; name: string };
declare const id: number;
declare const name: string;
declare const column: string;
declare const texts: TemplateStringsArray;
const db = database("reports");

export const all = sql<User>`select * from users`;
export const one = sql<User>`select * from users where id = ${id} and name = ${name}`;
export const other = db.sql<User>`select * from users where name = ${name}`;
export const inside = transaction((tx) => tx.sql<User>`select * from users where id = ${id}`.one());
export const grouped = (sql)<User>`select ${id}`;

// The pieces of a query.
const recent = sql.fragment`created > now() - ${name}::interval`;
export const joined = sql`select ${sql.id(column)} from users where ${sql.join([recent, recent], sql.fragment` and `)}`;
export const listed = sql`select * from users where id in ${sql.in([1, 2])}`;
export const added = sql`insert into users ${sql.values([{ id, name }], ["id", "name"])}`;
export const nested = sql`select * from users where ${id > 0 ? sql.fragment`id = ${id}` : sql.fragment`true`}`;

// Another function that takes the texts of a template.
function shown(strings: TemplateStringsArray, ...values: string[]): string {
  return strings.join("?") + values.join();
}
export const text = shown`'${name}'` + shown(texts);
