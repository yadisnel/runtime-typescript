import { db, sql } from "rt:sql";
type Row = { id: number };
export const a = await db.sql<Row>`select * from users`; // finds lint::sql-select-star
export const b = await sql<Row>`SELECT  DISTINCT u.* FROM users u`; // finds lint::sql-select-star
export const c = await sql<Row>`select id, * from users where id = ${1}`; // finds lint::sql-select-star
