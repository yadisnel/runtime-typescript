import { env } from "rt:config";
import { postgres } from "rt:postgres";
import type { Database } from "rt:sql";

let opened: Database | null = null;

/** The database of `DATABASE_URL`. Each core opens its own connections, with the first request that needs one. */
export function db(): Database {
  opened ??= postgres.connect(env.require("DATABASE_URL"));
  return opened;
}
