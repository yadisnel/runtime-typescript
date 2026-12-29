import { database, sql } from "rt:sql";

declare const name: string;

export const single = sql`select * from t where name = '${name}'`;
export const like = sql`select * from t where name like '%${name}%'`;
export const double = sql`select "${name}" from t`;
export const back = sql`select \`${name}\` from t`;
export const escaped = sql`select * from t where name = e'it\\'s ${name}'`;
export const dollars = sql`select $$${name}$$, $a$ $$ ${name} $a$`;
export const second = sql`select * from t where id = ${name} and name = '${name}' and other = ${name}`;
export const piece = sql.fragment`name = '${name}'`;
export const method = database().sql`select * from t where name = '${name}'`;
export const inner = sql`select * from t where ${sql.fragment`name = '${name}'`}`;
