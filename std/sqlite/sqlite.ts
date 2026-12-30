// The databases of SQLite (036 FR-009): one connection per core, whose queries wait for each other.

import type { HashMap } from "../collections/mod.ts";
import { i64 } from "../num/convert.ts";
import { answered, answeredNow, BACKUP, OPEN_FILE, sqlCall } from "../sql/calls.ts";
import { Connections } from "../sql/connections.ts";
import { Database } from "../sql/database.ts";
import { SqlError } from "../sql/errors.ts";
import { runnerOf, withConnection } from "../sql/runner.ts";
import { Duration } from "../time/duration.ts";

const BUSY_TIMEOUT = Duration.seconds(5);

/**
 * The file opens with the first query.
 * @example
 * ```ts
 * const db = sqlite.open(":memory:");
 * const row = await db.sql<{ total: i64 }>`select 1 + 1 as total`.one();
 * console.log(row.total); // 2
 * ```
 */
export function open(
  path: string,
  options: {
    readOnly?: boolean;
    create?: boolean;
    busyTimeout?: Duration;
    pragmas?: HashMap<string, string>;
  } = {},
): Database {
  const call = sqlCall(OPEN_FILE)
    .text(path)
    .flag(options.readOnly ?? false)
    .flag(options.create ?? true)
    .number(i64((options.busyTimeout ?? BUSY_TIMEOUT).totalMillis()));
  for (const [name, value] of options.pragmas ?? []) {
    call.text(name).text(value);
  }
  answeredNow(call);
  const id = call.numberAt(0);
  call.end();
  return new Database(new Connections("sqlite", id));
}

/**
 * Copies a database to a file while others use it.
 * @example
 * ```ts
 * async function backup(path: string): Promise<void> {
 *   const db = sqlite.open("shop.db");
 *   await sqlite.backup(db, path);
 *   await db.close();
 * }
 * ```
 */
export async function backup(db: Database, toPath: string): Promise<void> {
  const runner = runnerOf(db);
  if (runner.dialect !== "sqlite") {
    throw new SqlError("only a database of SQLite has a copy", "ERR_SQL_DATABASE");
  }
  await withConnection(runner, async (connection) => {
    const wait = i64(BUSY_TIMEOUT.totalMillis());
    (await answered(sqlCall(BACKUP).number(connection).text(toPath).number(wait))).end();
  });
}
