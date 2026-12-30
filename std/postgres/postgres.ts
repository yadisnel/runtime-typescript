// The databases of PostgreSQL (036 FR-007).

import { type Database, database } from "../sql/database.ts";
import { openServer, type ServerOptions } from "../sql/server.ts";
import type { Duration } from "../time/duration.ts";

export { copyFrom, copyTo } from "./copy.ts";
export { listen, type Notification } from "./listen.ts";

/** The options of a PostgreSQL database: those of any server, and its own. */
export interface PgOptions extends ServerOptions {
  /** How long the server lets a statement run. */
  statementTimeout?: Duration;
  /** The name of the program that the server shows. */
  applicationName?: string;
}

/**
 * Opens a PostgreSQL database by its address.
 * @example
 * ```ts
 * import { useDatabase } from "rt:sql";
 * function connect(url: string): void {
 *   useDatabase(postgres.connect(url, { max: 10, applicationName: "shop" }));
 * }
 * ```
 */
export function connect(url: string, options: PgOptions = {}): Database {
  return openServer("postgres", url, options);
}

/**
 * Sends `payload` to those that listen to `channel`.
 * @example
 * ```ts
 * async function placed(id: i64): Promise<void> {
 *   await postgres.notify("orders", String(id));
 * }
 * ```
 */
export async function notify(channel: string, payload: string): Promise<void> {
  await database().sql`select pg_notify(${channel}, ${payload})`.exec();
}
