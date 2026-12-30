// The databases of MySQL and MariaDB (036 FR-008).

import type { Database } from "../sql/database.ts";
import { openServer, type ServerOptions } from "../sql/server.ts";

/** The options of a MySQL database: those of any server. */
export interface MySqlOptions extends ServerOptions {}

/**
 * Opens a MySQL or MariaDB database by its address.
 * @example
 * ```ts
 * import { useDatabase } from "rt:sql";
 * function connect(url: string): void {
 *   useDatabase(mysql.connect(url, { max: 10 }));
 * }
 * ```
 */
export function connect(url: string, options: MySqlOptions = {}): Database {
  return openServer("mysql", url, options);
}
