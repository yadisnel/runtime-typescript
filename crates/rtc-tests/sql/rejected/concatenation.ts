import { database, sql, type SqlQuery, transaction } from "rt:sql";

declare const column: string;
declare const texts: TemplateStringsArray;
const db = database();

export const called = sql("select " + column);
export const given = sql<{ id: number }>("select 1");
export const template = sql(`select ${column}`);
export const empty = sql();
export const member = db.sql("select " + column);
export const inside = transaction((tx) => tx.sql("select " + column).one());
export const piece = sql.fragment("name = " + column);
export const forged = sql(texts);
export const cast = sql(["select " + column] as unknown as TemplateStringsArray);
export const grouped = (sql)("select " + column);

// A tag that goes on under another type.
export const applied = sql.call(undefined, texts);
export const all = sql.apply(undefined, [texts]);
export const bound = sql.bind(undefined);
export const renamed: (texts: TemplateStringsArray) => unknown = sql;
export const kept = [sql.fragment];
export const field: { sql: (texts: TemplateStringsArray) => unknown } = { sql };
function run(tag: (texts: TemplateStringsArray) => unknown): unknown {
  return tag(texts);
}
export const passed = run(db.sql);

// A wrapper has the same rule.
export function wrapped(strings: TemplateStringsArray): SqlQuery<void> {
  return sql(strings);
}
export const outer = wrapped("select " + column);
