// The checks that every database answers alike.
import { Bytes } from "rt:bytes";
import { tempDir, writeText } from "rt:fs";
import { decimal } from "rt:num";
import { type Database, migrate, migrationStatus, sql, SqlError } from "rt:sql";
import { PlainDate, PlainDateTime, PlainTime, Timestamp } from "rt:time";

interface User {
  id: i64;
  name: string;
  score: f64 | null;
}

interface Counted {
  n: i64;
}

interface Everything {
  flag: boolean;
  small: i32;
  large: i64;
  real_one: f64;
  exact: decimal;
  body: string;
  data: Bytes;
  moment: Timestamp;
  day: PlainDate;
  hour: PlainTime;
  local: PlainDateTime;
  note: { street: string; numbers: number[] };
  absent: string | null;
}

async function failure(action: () => Promise<unknown>): Promise<string> {
  try {
    await action();
    return "no error";
  } catch (error) {
    return error instanceof SqlError ? error.code : String(error);
  }
}

async function users(db: Database): Promise<void> {
  await db.sql`drop table if exists users`;
  await db.sql`create table users (id bigint primary key, name varchar(50) not null unique, score double precision)`;
}

async function count(db: Database): Promise<i64> {
  const { n } = await db.sql<Counted>`select count(*) as n from users`.one();
  return n;
}

async function lastId(db: Database): Promise<string> {
  await db.sql`drop table if exists numbered`;
  await db.sql`create table numbered (id bigint auto_increment primary key, v int)`;
  const { lastInsertId } = await db.sql`insert into numbered (v) values (${7})`.exec();
  await db.sql`drop table numbered`;
  return String(lastInsertId);
}

export async function queries(db: Database, name: string): Promise<string[]> {
  const lines: string[] = [];
  await users(db);
  const first = await db.sql`insert into users (id, name, score) values (${1}, ${"Ana"}, ${1.5})`.exec();
  lines.push(`inserted ${first.rowsAffected}`);
  const more = [{ id: 2, name: "Eva'; --" }, { id: 3, name: "日本 🎉" }];
  const { rowsAffected } = await db.sql`insert into users (id, name) ${sql.values(more, ["id", "name"])}`.exec();
  lines.push(`inserted ${rowsAffected}`);
  for (const user of await db.sql<User>`select id, name, score from users order by id`) {
    lines.push(`${user.id} ${user.name} ${user.score}`);
  }
  const ids: i64[] = [1, 3];
  const conditions = [sql.fragment`id in ${sql.in(ids)}`, sql.fragment`name <> ${"Ana"}`];
  const where = sql.join(conditions, sql.fragment` and `);
  const found = await db.sql<{ name: string }>`select ${sql.id("name")} from users where ${where}`;
  lines.push(`pieces ${found.map((row) => row.name).join(" ")}`);
  const none: i64[] = [];
  const nothing = await db.sql<{ id: i64 }>`select id from users where id in ${sql.in(none)} or id = ${3}`;
  const kept = await db.sql<{ id: i64 }>`select id from users where not id in ${sql.in(none)} and id not in ${sql.in(none)}`;
  lines.push(`empty ${nothing.length} ${kept.length}`);
  // It changes nothing, and the row was found.
  const same = await db.sql`update users set score = ${1.5} where id = ${1}`.exec();
  lines.push(`updated ${same.rowsAffected}`);
  const nobody = await db.sql<User>`select id, name, score from users where id = ${99}`.maybeOne();
  lines.push(`nobody ${nobody === undefined}`);
  // Several at once share the connections, and the same text runs again from its statement.
  const many = Array.from({ length: 300 }, (_, at) => at);
  const all = await Promise.all(
    many.map((at) => db.sql<{ id: i64 }>`select id from users where id = ${1 + at % 3}`.one()),
  );
  lines.push(`many ${all.reduce((sum, { id }) => sum + Number(id), 0)}`);
  lines.push(`last ${name === "mysql" || name === "mariadb" ? await lastId(db) : "1"}`);
  await db.sql`drop table users`;
  return lines;
}

async function everything(db: Database, name: string): Promise<void> {
  await db.sql`drop table if exists everything`;
  if (name === "postgres") {
    await db.sql`create table everything (flag boolean, small integer, large bigint, real_one double precision,
      exact numeric(20, 4), body text, data bytea, moment timestamptz, day date, hour time, local timestamp,
      note jsonb, absent text)`;
  } else if (name === "sqlite") {
    await db.sql`create table everything (flag integer, small integer, large integer, real_one real,
      exact text, body text, data blob, moment text, day text, hour text, local text, note text, absent text)`;
  } else {
    await db.sql`create table everything (flag tinyint(1), small int, large bigint, real_one double,
      exact decimal(20, 4), body text, data blob, moment timestamp(6), day date, hour time(6), local datetime(6),
      note json, absent text)`;
  }
}

export async function types(db: Database, name: string): Promise<string[]> {
  await everything(db, name);
  const large: i64 = 9223372036854775807;
  await db.sql`insert into everything values (${true}, ${-7}, ${large}, ${0.1}, ${decimal.parse("-12.5000")},
    ${"ñ\n"}, ${Bytes.from("ab")}, ${Timestamp.parse("2026-12-29T10:20:30.123456Z")},
    ${new PlainDate(2024, 2, 29)}, ${new PlainTime(1, 2, 3)}, ${PlainDateTime.parse("1980-12-31T23:59:59.5")},
    ${'{"street":"Mayor","numbers":[1,2.5]}'}, ${null})`;
  const row = await db.sql<Everything>`select flag, small, large, real_one, exact, body, data, moment, day, hour, local,
    note, absent from everything`.one();
  await db.sql`drop table everything`;
  return [
    String(row.flag),
    String(row.small),
    String(row.large),
    String(row.real_one),
    row.exact.toString(),
    JSON.stringify(row.body),
    row.data.toHex(),
    row.moment.toString(),
    row.day.toString(),
    row.hour.toString(),
    row.local.toString(),
    `${row.note.street} ${row.note.numbers.join(" ")}`,
    String(row.absent),
  ];
}

export async function streams(db: Database): Promise<string[]> {
  await users(db);
  const rows = Array.from({ length: 1000 }, (_, at) => ({ id: at, name: `n${at}` }));
  await db.sql`insert into users (id, name) ${sql.values(rows, ["id", "name"])}`;
  let sum = 0;
  let seen = 0;
  for await (const { id } of db.sql<User>`select id, name, score from users order by id`.stream()) {
    sum += Number(id);
    seen += 1;
  }
  let first = 0;
  for await (const { id } of db.sql<User>`select id, name, score from users order by id`.stream()) {
    first += Number(id);
    if (Number(id) === 5) {
      break;
    }
  }
  const after = await count(db);
  await db.sql`drop table users`;
  return [`${seen} ${sum}`, String(first), String(after)];
}

export async function transactions(db: Database): Promise<string[]> {
  const lines: string[] = [];
  await users(db);
  await db.transaction(async (tx) => {
    await tx.sql`insert into users (id, name) values (${1}, ${"a"})`;
  });
  const undone = await failure(() => db.transaction(async (tx) => {
    await tx.sql`insert into users (id, name) values (${2}, ${"b"})`;
    throw new Error("no");
  }));
  lines.push(`${undone} ${await count(db)}`);
  await db.transaction(
    async (tx) => {
      const inner = await failure(() => tx.savepoint(async (nested) => {
        await nested.sql`insert into users (id, name) values (${3}, ${"c"})`;
        await nested.sql`insert into users (id, name) values (${4}, ${"a"})`;
      }));
      lines.push(inner);
      await tx.savepoint((nested) =>
        nested.sql`insert into users (id, name) values (${5}, ${"e"})`.exec());
    },
    { isolation: "serializable" },
  );
  lines.push(String(await count(db)));
  const reading = await db.transaction(
    (tx) => tx.sql<Counted>`select count(*) as n from users`.one(),
    { readOnly: true },
  );
  lines.push(String(reading.n));
  await db.sql`drop table users`;
  return lines;
}

export async function errors(db: Database): Promise<string[]> {
  const lines: string[] = [];
  await users(db);
  await db.sql`insert into users (id, name) values (${1}, ${"a"})`;
  lines.push(
    await failure(() => db.sql`insert into users (id, name) values (${2}, ${"a"})`.exec()),
  );
  lines.push(
    await failure(() => db.sql<User>`select id, name, score from users where id = 0`.one()),
  );
  lines.push(await failure(async () => await db.sql<User>`select id, name from users`));
  lines.push(await failure(async () => await db.sql<{ id: string }>`select id from users`));
  lines.push(await failure(async () => await db.sql`selec 1`));
  lines.push(await failure(async () => await db.sql`select nothing_here from users`));
  // The connection goes on after each one.
  lines.push(String(await count(db)));
  await db.sql`drop table users`;
  return lines;
}

export async function pool(db: Database): Promise<string[]> {
  await db.sql<{ v: i64 }>`select 1 as v`;
  const { open, idle, waiting, acquired } = db.stats();
  await db.close();
  return [
    `${open} ${idle} ${waiting} ${acquired}`,
    await failure(async () => await db.sql`select 1`),
  ];
}

export async function migrations(db: Database): Promise<string[]> {
  const folder = await tempDir();
  const dir = folder.path;
  await db.sql`drop table if exists rt_migrations`;
  await db.sql`drop table if exists homes`;
  await writeText(
    `${dir}/0001_homes.sql`,
    "create table homes (id integer);\ninsert into homes values (1);",
  );
  await writeText(`${dir}/0001_homes.down.sql`, "drop table homes;");
  await writeText(`${dir}/0002_street.sql`, "alter table homes add column street varchar(20);");
  await writeText(`${dir}/0002_street.down.sql`, "alter table homes drop column street;");
  const lines: string[] = [];
  // Two at the same time: each migration runs once.
  const both = await Promise.all([migrate({ database: db, dir }), migrate({ database: db, dir })]);
  lines.push(String(both.reduce((sum, one) => sum + one.applied.length, 0)));
  const status = await migrationStatus({ database: db, dir });
  lines.push(status.map((one) => `${one.name}=${one.applied}`).join(" "));
  const back = await migrate({ database: db, dir, target: "0" });
  lines.push(back.undone.join(" "));
  const again = await migrate({ database: db, dir, target: "1" });
  lines.push(again.applied.join(" "));
  await writeText(`${dir}/0001_homes.sql`, "create table homes (id bigint);");
  lines.push(await failure(() => migrate({ database: db, dir })));
  await db.sql`drop table homes`;
  await db.sql`drop table rt_migrations`;
  return lines;
}
