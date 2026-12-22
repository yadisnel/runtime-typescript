import type { SqlFragment } from "rt:sql";
import { db, sql } from "rt:sql";
const byName = sql.fragment`order by name`;
export async function run(column: string, order: SqlFragment, parts: SqlFragment[], ascending: boolean): Promise<void> {
  await sql`select ${sql.id(column)} from users`; // finds lint::sql-unchecked
  await db.sql`select id from users ${order}`; // finds lint::sql-unchecked
  await sql`select id from users where ${sql.join(parts, sql.fragment` and `)}`; // finds lint::sql-unchecked
  await sql`select id from users where ${sql.join([byName], order)}`; // finds lint::sql-unchecked
  await sql`select id from users ${ascending ? byName : sql.fragment`order by age`}`; // finds lint::sql-unchecked
  await sql`select id from users ${sql.fragment`where ${sql.id(column)} = 1`}`; // finds lint::sql-unchecked
}
