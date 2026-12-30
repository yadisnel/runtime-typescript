// The database of the registry, whose address is in `DATABASE_URL`.
import { env } from "rt:config";
import { postgres } from "rt:postgres";
import { SqlError, useDatabase } from "rt:sql";

const LOCAL = "postgres://registry@localhost/registry";
const UNIQUE = "23505";

useDatabase(postgres.connect(env.get("DATABASE_URL") ?? LOCAL));

/** Whether a row was not written because there is another one with its values. */
export function isTaken(error: unknown): boolean {
  return error instanceof SqlError && error.sqlState === UNIQUE;
}
