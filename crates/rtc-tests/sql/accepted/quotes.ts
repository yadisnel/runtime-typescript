import { sql } from "rt:sql";

declare const name: string;

export const after = sql`select 'it''s', "a""b" from t where name = ${name}`;
export const escaped = sql`select e'it\\'s' from t where name = ${name}`;
export const slash = sql`select 'c:\\' from t where name = ${name}`;
export const dollars = sql`select $$it's$$, $a$ $$ ' $a$ from t where name = ${name}`;
export const line = sql`select 1 -- it's one
  from t where name = ${name}`;
export const comment = sql`select /* it's /* "one" */ ' */ 1 from t where name = ${name}`;
export const between = sql`select ${name} || ' and ' || ${name}`;
export const like = sql`select * from t where name like ${name} || '%'`;
