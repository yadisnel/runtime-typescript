// The databases of MySQL and MariaDB (036 FR-008).

import type { Database } from "../sql/database.ts";
import { openServer, type ServerOptions } from "../sql/server.ts";

export interface MySqlOptions extends ServerOptions {}

export function connect(url: string, options: MySqlOptions = {}): Database {
  return openServer("mysql", url, options);
}
