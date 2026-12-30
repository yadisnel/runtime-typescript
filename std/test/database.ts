// The database in memory of `testServer` (055 FR-005). `rt test` adds this module to the program when a test names it.
// @internal

import { exists } from "../fs/file.ts";
import { type Database, database, hasDatabase, useDatabase } from "../sql/database.ts";
import { migrate } from "../sql/migrate.ts";
import { open } from "../sqlite/sqlite.ts";
import { hosted } from "./server.ts";

const MEMORY = ":memory:";
const MIGRATIONS = "migrations";

/** Makes `db` the database of `sql`, with the migrations of the project. What it gives puts back the one before. */
export async function use(db: Database): Promise<() => Promise<void>> {
  const before = hasDatabase() ? database() : undefined;
  useDatabase(db);
  const close = async (): Promise<void> => {
    if (before !== undefined) {
      useDatabase(before);
    }
    await db.close();
  };
  try {
    if (await exists(MIGRATIONS)) {
      await migrate();
    }
  } catch (error) {
    await close();
    throw error;
  }
  return close;
}

hosted.databases.set("memory", () => use(open(MEMORY)));
