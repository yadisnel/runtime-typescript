// The databases of SQLite in a file: how they open, and a copy of one that is made while others use it.
import { HashMap } from "rt:collections";
import { tempDir } from "rt:fs";
import { postgres } from "rt:postgres";
import { type Database, SqlError } from "rt:sql";
import { sqlite } from "rt:sqlite";
import { Duration } from "rt:time";

const ROWS = 2000;

interface Counted {
  count: i64;
  total: i64;
}

async function failure(action: () => Promise<unknown>): Promise<string> {
  try {
    await action();
    return "no error";
  } catch (error) {
    return error instanceof SqlError ? error.code : String(error);
  }
}

async function counted(db: Database): Promise<string> {
  const { count, total } = await db.sql<Counted>`
    select count(*) as count, coalesce(sum(value), 0) as total from t`.one();
  return `${count} ${total}`;
}

async function opened(path: string): Promise<string[]> {
  const none = sqlite.open(`${path}-none`, { create: false });
  const reader = sqlite.open(path, { readOnly: true });
  const pragmas = new HashMap<string, string>([["user_version", "7"]]);
  const marked = sqlite.open(path, { pragmas, busyTimeout: Duration.millis(50) });
  const lines = [
    `no file: ${await failure(() => none.sql`select 1 as one`.exec())}`,
    `reads: ${await counted(reader)}`,
    `writes: ${await failure(() => reader.sql`insert into t (value) values (1)`.exec())}`,
    `pragma: ${
      (await marked.sql<{ user_version: i64 }>`select user_version from pragma_user_version`.one())
        .user_version
    }`,
  ];
  for (const db of [none, reader, marked]) {
    await db.close();
  }
  return lines;
}

async function copied(db: Database, folder: string): Promise<string[]> {
  const to = `${folder}/copy.db`;
  // The transaction has written and has not ended, so the copy has nothing of it.
  const other = sqlite.open(`${folder}/own.db`);
  const undone = await failure(() =>
    other.transaction(async (tx) => {
      await tx.sql`insert into t (value) values (1000000)`.exec();
      await sqlite.backup(db, to);
      throw new Error("not this one");
    })
  );
  await other.close();
  await db.sql`delete from t where value > 10`.exec();
  const copy = sqlite.open(to, { create: false });
  const lines = [`undone: ${undone}`, `copy: ${await counted(copy)}`, `own: ${await counted(db)}`];
  await copy.close();

  // A second copy takes the place of the first one.
  await sqlite.backup(db, to);
  const again = sqlite.open(to, { readOnly: true });
  lines.push(`again: ${await counted(again)}`);
  await again.close();
  lines.push(`no folder: ${await failure(() => sqlite.backup(db, `${folder}/none/copy.db`))}`);
  const server = postgres.connect("postgres://nobody@127.0.0.1:1/none");
  lines.push(`another database: ${await failure(() => sqlite.backup(server, to))}`);
  await server.close();
  return lines;
}

export async function run(): Promise<string> {
  await using folder = await tempDir();
  const path = `${folder.path}/own.db`;
  const db = sqlite.open(path);
  await db.sql`create table t (value integer not null)`.exec();
  await db.transaction(async (tx) => {
    for (let value = 1; value <= ROWS; value += 1) {
      await tx.sql`insert into t (value) values (${value})`.exec();
    }
  });
  const lines = [...await opened(path), ...await copied(db, folder.path)];
  await db.close();
  lines.push(`closed: ${await failure(() => sqlite.backup(db, `${folder.path}/late.db`))}`);
  return lines.join("\n");
}
