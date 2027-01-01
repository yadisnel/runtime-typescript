// The same checks on each database of `rt:sql`: `/<database>/<check>` answers what the check saw.
import { mysql } from "rt:mysql";
import { postgres } from "rt:postgres";
import { type Database, SqlError, useDatabase } from "rt:sql";
import { sqlite } from "rt:sqlite";

import { deadlock } from "./deadlock.ts";
import { left, sleeps } from "./left.ts";
import { copies, listens, swallowed } from "./postgres.ts";
import { sessions } from "./sessions.ts";
import { errors, migrations, pool, queries, streams, transactions, types } from "./shared.ts";

const ACCOUNT = "test";

/** The servers of `e2e/compose.yaml`, whose names are those of its network. */
function open(name: string): Database {
  switch (name) {
    case "postgres":
      return postgres.connect(`postgres://postgres:${ACCOUNT}@postgres/postgres`, { max: 2 });
    case "mysql":
      return mysql.connect(`mysql://root:${ACCOUNT}@mysql/mysql`, { max: 2, tls: false });
    case "mariadb":
      return mysql.connect(`mariadb://root:${ACCOUNT}@mariadb/mysql`, { max: 2, tls: false });
    default:
      return sqlite.open(":memory:");
  }
}

/** The check of the sessions, and its table away. */
async function withoutRecords(db: Database): Promise<string[]> {
  await db.sql`drop table if exists rt_records`;
  const lines = await sessions(db);
  await db.sql`drop table rt_records`;
  return lines;
}

async function answer(name: string, check: string, db: Database): Promise<string[]> {
  switch (check) {
    case "queries":
      return await queries(db, name);
    case "types":
      return await types(db, name);
    case "streams":
      return await streams(db);
    case "transactions":
      return await transactions(db);
    case "deadlock":
      return await deadlock(db);
    case "swallowed":
      return await swallowed(db);
    case "errors":
      return await errors(db);
    case "migrations":
      return await migrations(db);
    case "pool":
      return await pool(db);
    case "sleeps":
      return await sleeps(db, name);
    case "left":
      return await left(db, name);
    case "copies":
      return await copies(db);
    case "sessions":
      return await withoutRecords(db);
    case "listens":
      return await listens(db);
    default:
      return ["there is no such check"];
  }
}

export default {
  async fetch(request: Request): Promise<Response> {
    const [, name = "", check = ""] = new URL(request.url).pathname.split("/");
    const db = open(name);
    useDatabase(db);
    try {
      return new Response((await answer(name, check, db)).join("\n"));
    } catch (error) {
      const text = error instanceof SqlError
        ? `${error.code} ${error.sqlState ?? "-"} ${error.message}`
        : String(error);
      return new Response(text, { status: 500 });
    } finally {
      await db.close();
    }
  },
};
