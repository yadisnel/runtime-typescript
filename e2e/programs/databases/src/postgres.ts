// What only PostgreSQL has: `COPY` and notifications.
import { postgres } from "rt:postgres";
import { type Database, SqlError } from "rt:sql";

interface Item {
  id: i32;
  name: string | null;
}

async function* generated(count: i32): AsyncGenerator<(i32 | string | null)[]> {
  for (let id: i32 = 1; id <= count; id += 1) {
    yield [id, id % 2 === 0 ? null : `ñ\t${id}`];
  }
}

export async function copies(db: Database): Promise<string[]> {
  const lines: string[] = [];
  await db.sql`drop table if exists items`;
  await db.sql`create table items (id integer primary key, name text)`;
  lines.push(`in ${await postgres.copyFrom("public.items", ["id", "name"], generated(5000))}`);
  let count = 0;
  let last = "";
  for await (const { id, name } of postgres.copyTo(
    db.sql<Item>`select id, name from items order by id`,
  )) {
    count += 1;
    last = `${id} ${name}`;
  }
  lines.push(`out ${count} ${last}`);
  try {
    await postgres.copyFrom("items", ["id", "name"], [[9001, "a"], [1, "twice"]]);
  } catch (error) {
    lines.push(
      error instanceof SqlError
        ? `${error.code} ${error.sqlState} ${error.constraint}`
        : String(error),
    );
  }
  const { n } = await db.sql<{ n: i64 }>`select count(*) as n from items`.one();
  lines.push(`left ${n}`);
  await db.sql`drop table items`;
  return lines;
}

/** A transaction whose program does not look at the error of a query. */
export async function swallowed(db: Database): Promise<string[]> {
  const lines: string[] = [];
  await db.sql`drop table if exists items`;
  await db.sql`create table items (id integer primary key, name text)`;
  try {
    await db.transaction(async (tx) => {
      await tx.sql`insert into items (id) values (1)`;
      try {
        await tx.sql`insert into items (id) values (1)`;
      } catch {
        lines.push("seen");
      }
    });
    lines.push("no error");
  } catch (error) {
    lines.push(error instanceof SqlError ? `${error.code} ${error.sqlState}` : String(error));
  }
  const { n } = await db.sql<{ n: i64 }>`select count(*) as n from items`.one();
  lines.push(String(n));
  await db.sql`drop table items`;
  return lines;
}

export async function listens(db: Database): Promise<string[]> {
  const lines: string[] = [];
  const hear = async (): Promise<void> => {
    for await (const { channel, payload } of postgres.listen("orders", { database: db })) {
      lines.push(`${channel} ${payload}`);
      if (payload === "end") {
        break;
      }
    }
  };
  const heard = hear();
  // Nothing says when somebody listens, so the server is asked for its connections.
  let isListening = false;
  while (!isListening) {
    const { n } = await db.sql<{ n: i64 }>`
      select count(*) as n from pg_stat_activity where query ilike 'listen%'`.one();
    isListening = n > 0;
  }
  await postgres.notify("others", "no");
  await postgres.notify("orders", "it's 1");
  await postgres.notify("orders", "end");
  await heard;
  return lines;
}
