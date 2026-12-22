import { db, sql } from "rt:sql";
type Row = { id: number };
export const a = await db.sql<Row>`select id from users`;
export const b = await sql<Row>`select count(*) as id, 2 * 3 as six from users where name = 'select *'`;
export const c = await sql`select * from users`;
