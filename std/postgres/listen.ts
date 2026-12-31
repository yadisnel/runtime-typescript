// The notifications of PostgreSQL: a connection of its own for each loop, which opens again when it breaks.

import { answered, LEAVE, NOTIFIED, SCRIPT, sqlCall } from "../sql/calls.ts";
import type { Connections } from "../sql/connections.ts";
import { type Database, database } from "../sql/database.ts";
import { SqlError } from "../sql/errors.ts";
import { poolOf, quoted } from "./pool.ts";

/** A message that `NOTIFY` sends to a channel. */
export interface Notification {
  channel: string;
  payload: string;
}

/** How long to wait before the second attempt, in milliseconds. Each one waits twice as long as the one before. */
const FIRST_WAIT = 100;
const LONGEST_WAIT = 10_000;

async function leave(connection: i64): Promise<void> {
  (await answered(sqlCall(LEAVE).number(connection))).end();
}

async function listening(pool: Connections, name: string): Promise<i64> {
  const connection = await pool.dedicated();
  try {
    (await answered(sqlCall(SCRIPT).number(connection).text(`listen ${name}`))).end();
    return connection;
  } catch (error) {
    await leave(connection);
    throw error;
  }
}

function isBroken(error: unknown): boolean {
  return error instanceof SqlError && error.code === "ERR_SQL_CONNECTION";
}

/** Listens again, for as long as the server does not answer. */
async function again(pool: Connections, name: string): Promise<i64> {
  for (let wait = FIRST_WAIT;; wait = Math.min(wait * 2, LONGEST_WAIT)) {
    await new Promise<void>((done) => {
      setTimeout(done, wait);
    });
    try {
      return await listening(pool, name);
    } catch (error) {
      if (!isBroken(error)) {
        throw error;
      }
    }
  }
}

async function next(connection: i64): Promise<Notification | undefined> {
  try {
    const call = await answered(sqlCall(NOTIFIED).number(connection));
    const notification = { channel: call.textAt(0), payload: call.textAt(1) };
    call.end();
    return notification;
  } catch (error) {
    if (isBroken(error)) {
      return undefined;
    }
    throw error;
  }
}

/**
 * The notifications of a channel from now on. Those that the server sends while the connection opens again are lost, as
 * for any client. An error of the first connection ends the loop.
 * @example
 * ```ts
 * async function follow(): Promise<void> {
 *   for await (const { payload } of postgres.listen("orders")) {
 *     console.log(payload);
 *   }
 * }
 * ```
 */
export async function* listen(
  channel: string,
  options: { database?: Database } = {},
): AsyncGenerator<Notification, void, void> {
  const pool = poolOf(options.database ?? database());
  const name = quoted(channel);
  let connection: i64 | undefined = await listening(pool, name);
  try {
    while (true) {
      const notification = await next(connection);
      if (notification === undefined) {
        const broken = connection;
        connection = undefined;
        await leave(broken);
        connection = await again(pool, name);
      } else {
        yield notification;
      }
    }
  } finally {
    if (connection !== undefined) {
      await leave(connection);
    }
  }
}
