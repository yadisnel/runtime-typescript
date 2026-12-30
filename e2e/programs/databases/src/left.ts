// What a query does when the client of its request leaves (036 FR-004).
import type { Database } from "rt:sql";
import { sleep } from "rt:timer";

/** How the sleep of each database ended. */
const ends = new Map<string, string>();
const PAUSE = 100;
const TRIES = 100;

interface Counted {
  n: i64;
}

/** Runs a query that lasts longer than the test. */
export async function sleeps(db: Database, name: string): Promise<string[]> {
  try {
    if (name === "postgres") {
      await db.sql<Counted>`select 1 as n from pg_sleep(60)`;
    } else {
      await db.sql<Counted>`select sleep(60) as n`;
    }
    ends.set(name, "it ended");
  } catch (error) {
    ends.set(
      name,
      error instanceof DOMException ? `${error.name}: ${error.message}` : String(error),
    );
  }
  return [];
}

async function running(db: Database, name: string): Promise<i64> {
  const query = name === "postgres"
    ? db.sql<
        Counted
      >`select count(*) as n from pg_stat_activity where state = 'active' and query like '%pg_sleep(60)'`
    : db.sql<
        Counted
      >`select count(*) as n from information_schema.processlist where info like 'select sleep(60)%'`;
  const { n } = await query.one();
  return n;
}

/** What `sleeps` got, once the server runs it no more, and the connections that are left in use. */
export async function left(db: Database, name: string): Promise<string[]> {
  let tries = 0;
  while (tries < TRIES && (!ends.has(name) || await running(db, name) > 0)) {
    tries += 1;
    await sleep(PAUSE);
  }
  const { open, idle } = db.stats();
  return [
    ends.get(name) ?? "it still waits",
    `${await running(db, name)} running`,
    `${open - idle} in use`,
  ];
}
