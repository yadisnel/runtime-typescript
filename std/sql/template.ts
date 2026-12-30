// `sql` and the functions that make its pieces (036 FR-002).

import { database } from "./database.ts";
import { SqlFragment, type SqlValue } from "./fragment.ts";
import { SqlQuery } from "./query.ts";
import { runnerOf } from "./runner.ts";

/**
 * A query on the database of the project. Every value between its texts is a parameter.
 * @example
 * ```ts
 * async function userOf(email: string): Promise<{ id: i64; name: string } | undefined> {
 *   return await sql<{ id: i64; name: string }>`select id, name from users where email = ${email}`.maybeOne();
 * }
 * ```
 */
export function sql<Row = void>(strings: TemplateStringsArray, ...values: SqlValue[]): SqlQuery<
  Row
> {
  return new SqlQuery<Row>(SqlFragment.ofTemplate(strings, values), () => runnerOf(database()));
}
sql.id = (name: string): SqlFragment => SqlFragment.ofName(name);
sql.join = (parts: SqlFragment[], separator: SqlFragment): SqlFragment =>
  SqlFragment.joined(parts, separator);
sql.fragment = (strings: TemplateStringsArray, ...values: SqlValue[]): SqlFragment =>
  SqlFragment.ofTemplate(strings, values);
sql.values = <T extends object>(rows: T[], columns: (keyof T & string)[]): SqlFragment =>
  SqlFragment.ofRows(rows, columns);
sql.in = <T extends SqlValue>(values: T[]): SqlFragment => SqlFragment.ofList(values);
