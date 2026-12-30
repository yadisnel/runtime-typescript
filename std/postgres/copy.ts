// `COPY` of PostgreSQL in both directions (036 FR-007).

import { partOfAny } from "../bytes/bytes.ts";
import type { Call } from "../lang/calls.ts";
import {
  answered,
  COPIED_ROWS,
  COPY_IN,
  COPY_OUT,
  END,
  END_COPY,
  SEND_ROWS,
  sqlCall,
} from "../sql/calls.ts";
import { database } from "../sql/database.ts";
import { SqlError } from "../sql/errors.ts";
import type { SqlValue } from "../sql/fragment.ts";
import { fieldsOf, packed } from "../sql/packed.ts";
import { type Parameter, parameterOf } from "../sql/parameter.ts";
import { hasRows, rowsIn, SqlQuery } from "../sql/query.ts";
import { inTurn, withConnection } from "../sql/runner.ts";
import { checked, poolOf, quoted } from "./pool.ts";

/** How many rows go to the server at once. */
const BATCH = 256;

async function done(call: Call): Promise<void> {
  (await answered(call)).end();
}

/** Ends the rows, which the table keeps when there is no `reason`, and gives how many there are. */
async function ended(connection: i64, reason: string): Promise<i64> {
  const call = await answered(sqlCall(END_COPY).number(connection).text(reason));
  const count = call.numberAt(0);
  call.end();
  return count;
}

async function send(connection: i64, values: Parameter[]): Promise<void> {
  await done(sqlCall(SEND_ROWS).number(connection).bytes(partOfAny(packed(values))));
}

async function sendAll(
  connection: i64,
  columns: string[],
  rows: AsyncIterable<SqlValue[]> | Iterable<SqlValue[]>,
): Promise<void> {
  let values: Parameter[] = [];
  for await (const row of rows) {
    if (row.length !== columns.length) {
      const counts = `a row has ${row.length} values for ${columns.length} columns`;
      throw new SqlError(counts, "ERR_SQL_PARAMETER");
    }
    values.push(...row.map((value, at) => parameterOf(value, columns[at] ?? "")));
    if (values.length >= BATCH * columns.length) {
      await send(connection, values);
      values = [];
    }
  }
  if (values.length > 0) {
    await send(connection, values);
  }
}

/** Takes back the rows of a `COPY` that failed with `error`, and gives the error for the program. */
async function takenBack(connection: i64, error: unknown): Promise<unknown> {
  try {
    await ended(connection, "the program did not give all the rows");
    return error;
  } catch (second) {
    // The server answers with an error to a `COPY` that stops, and a lost connection has none by now.
    return error instanceof Error ? error : second;
  }
}

/**
 * Adds rows to a table, all of them or none, and gives how many. The table may have the name of its schema before.
 * @example
 * ```ts
 * async function load(names: string[]): Promise<i64> {
 *   return await postgres.copyFrom("users", ["name"], names.map((name) => [name]));
 * }
 * ```
 */
export async function copyFrom(
  table: string,
  columns: string[],
  rows: AsyncIterable<SqlValue[]> | Iterable<SqlValue[]>,
): Promise<i64> {
  if (columns.length === 0) {
    throw new SqlError("a copy has a column at least", "ERR_SQL_PARAMETER");
  }
  const name = table.split(".").map(quoted).join(".");
  const names = columns.map(quoted).join(", ");
  return await withConnection(poolOf(database()), async (connection) => {
    await done(sqlCall(COPY_IN).number(connection).text(name).text(names));
    try {
      await sendAll(connection, columns, rows);
    } catch (error) {
      throw await takenBack(connection, error);
    }
    return await ended(connection, "");
  });
}

/**
 * The rows of a query without parameters, which come as the loop asks for them.
 * @example
 * ```ts
 * import { sql } from "rt:sql";
 * async function print(): Promise<void> {
 *   for await (const row of postgres.copyTo(sql<{ name: string }>`select name from users`)) {
 *     console.log(row.name);
 *   }
 * }
 * ```
 */
export async function* copyTo<Row>(query: SqlQuery<Row>): AsyncGenerator<Row, void, void> {
  const { runner, fragment } = SqlQuery.partsIn(query);
  const { text, values } = fragment.render(checked(runner).dialect);
  if (values.length > 0) {
    throw new SqlError("a query of COPY has no parameters", "ERR_SQL_PARAMETER");
  }
  const fields = fieldsOf<Row>().text;
  const session = await runner.session();
  const { connection } = session;
  try {
    const copy = await inTurn(session, async () => {
      const call = await answered(sqlCall(COPY_OUT).number(connection).text(text));
      const id = call.numberAt(0);
      call.end();
      return id;
    });
    try {
      while (true) {
        const call = await inTurn(session, () =>
          answered(sqlCall(COPIED_ROWS).number(connection).number(copy).text(fields)));
        const isLast = !hasRows(call);
        yield* rowsIn<Row>(call);
        if (isLast) {
          return;
        }
      }
    } finally {
      await inTurn(session, () => done(sqlCall(END).number(connection).number(copy)));
    }
  } finally {
    session.end();
  }
}
