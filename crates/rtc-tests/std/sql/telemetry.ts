// The metrics of the queries of `rt:sql`, on SQLite (036 FR-010).
import { metrics } from "rt:metrics";
import { sql, useDatabase } from "rt:sql";
import { sqlite } from "rt:sqlite";

interface Item {
  id: i64;
}

/** The numbers of the metrics of `rt:sql` that do not depend on the clock. */
async function numbers(): Promise<string[]> {
  const lines = (await metrics.collect()).split("\n");
  return lines.filter((line) =>
    line.startsWith("rt_sql_") && !line.includes("_seconds_bucket") && !line.includes("_seconds_sum")
  );
}

export async function run(): Promise<string> {
  const db = sqlite.open(":memory:");
  useDatabase(db, "shop");
  await db.sql`create table items (id integer primary key)`;
  // The length of a list and the spaces make no other statement.
  await db.sql`insert into items (id) ${sql.values([{ id: 1 }, { id: 2 }], ["id"])}`;
  await db.sql`insert into items (id)
    ${sql.values([{ id: 3 }], ["id"])}`;
  await db.sql<Item>`select id from items where id in ${sql.in([1, 2, 3])}`;
  await db.sql<Item>`select id from items where id in ${sql.in([1])}`;
  for await (const _ of db.sql<Item>`select id from items`.stream()) {
    // Every row is read.
  }
  await db.transaction(async (tx) => {
    await tx.savepoint((inner) => inner.sql`delete from items where id = ${1}`.exec());
  });
  await db.sql`insert into items (id) values (${2})`.exec().catch(() => {});
  const lines = await numbers();

  // A program that makes statements without end has a limit of them.
  for (let at = 0; at < 600; at += 1) {
    await db.sql`select 1 as ${sql.id(`c${at}`)}`;
  }
  const others = (await numbers()).filter((line) => line.includes("statement=\"other\"")).length;
  await db.close();
  return [...lines, `with other: ${others}`].join("\n");
}
