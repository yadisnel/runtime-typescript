import { db, sql } from "rt:sql";
const TABLE = "users";
const byName = sql.fragment`order by name`;
export async function run(id: number, name: string, ids: number[]): Promise<void> {
  await sql`select id from users where id = ${id} and name = ${name}`;
  await db.sql`select id from ${sql.id(TABLE)} ${byName}`;
  await sql`select id from users where ${sql.join([sql.fragment`id = ${id}`, sql.fragment`age = 1`], sql.fragment` and `)}`;
  await sql`select id from users where id in ${sql.in(ids)}`;
}
