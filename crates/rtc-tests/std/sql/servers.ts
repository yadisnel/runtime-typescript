// What `rt:postgres` and `rt:mysql` do before there is a connection (036 FR-007, FR-008).

import { mysql } from "rt:mysql";
import { postgres } from "rt:postgres";
import { type Database, sql, SqlError, useDatabase } from "rt:sql";
import { sqlite } from "rt:sqlite";
import { Duration } from "rt:time";

const lines: string[] = [];

async function failure(title: string, run: () => Promise<void>): Promise<void> {
  try {
    await run();
    lines.push(`${title} no error`);
  } catch (error) {
    const text = error instanceof SqlError ? `${error.code}: ${error.message}` : "another";
    lines.push(`${title} ${text}`);
  }
}

function shown(title: string, db: Database): void {
  const { open, idle, waiting, acquired } = db.stats();
  lines.push(`${title} ${open} ${idle} ${waiting} ${acquired}`);
}

export async function run(): Promise<string> {
  shown("postgres", postgres.connect("postgres://ana@db.example.com/shop"));
  shown("mysql", mysql.connect("mariadb://ana@db.example.com/shop", { max: 2, tls: false }));
  const named = postgres.connect("postgres://ana@db.example.com/shop", {
    min: 1,
    max: 4,
    idleTimeout: Duration.seconds(30),
    connectTimeout: Duration.seconds(2),
    statementTimeout: Duration.seconds(5),
    applicationName: "shop",
    tls: { servername: "db", minVersion: "1.3" },
  });
  shown("options", named);
  await failure("address", async () => {
    postgres.connect("mysql://ana:secret@db");
  });
  await failure("parameter", async () => {
    mysql.connect("mysql://ana:secret@db?charset=x");
  });

  useDatabase(sqlite.open(":memory:"));
  await failure("listen", async () => {
    for await (const { payload } of postgres.listen("orders")) {
      lines.push(payload);
    }
  });
  await failure("copy from", async () => {
    await postgres.copyFrom("items", ["id"], [[1]]);
  });
  await failure("copy to", async () => {
    for await (const row of postgres.copyTo(sql<{ id: i32 }>`select 1 as id`)) {
      lines.push(String(row.id));
    }
  });

  useDatabase(postgres.connect("postgres://ana@db.example.com/shop"));
  await failure("no columns", async () => {
    await postgres.copyFrom("items", [], []);
  });
  await failure("name", async () => {
    await postgres.copyFrom("items; select 1", ["id"], []);
  });
  await failure("parameters", async () => {
    for await (const row of postgres.copyTo(sql<{ id: i32 }>`select ${1} as id`)) {
      lines.push(String(row.id));
    }
  });
  return lines.join("\n");
}
