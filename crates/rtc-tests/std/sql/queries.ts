// The queries of `rt:sql` on a database of SQLite in memory.
import { Bytes } from "rt:bytes";
import { decimal } from "rt:num";
import { sql, SqlError, useDatabase } from "rt:sql";
import { sqlite } from "rt:sqlite";
import { PlainDate, PlainDateTime, PlainTime, Timestamp } from "rt:time";
import type { Max, Min, MinLength } from "rt:validate";

const lines: string[] = [];

function show(name: string, value: string): void {
  lines.push(`${name}: ${value}`);
}

async function failure(name: string, action: () => Promise<unknown>): Promise<void> {
  try {
    await action();
    show(name, "no error");
  } catch (error) {
    const isSql = error instanceof SqlError;
    show(name, isSql ? `${error.code} ${error.message}` : String(error));
  }
}

interface Limited {
  id: i64 & Min<1>;
  name: string & MinLength<1>;
  units: (i32 & Min<0> & Max<10>) | null;
  rate: number & Max<1>;
}

interface User {
  id: i64;
  name: string;
  state: "on" | "off";
  score: f64 | null;
}

interface Everything {
  flag: boolean;
  small: i32;
  large: i64;
  real: f64;
  exact: decimal;
  huge: bigint;
  text: string;
  bytes: Bytes;
  at: Timestamp;
  date: Date;
  day: PlainDate;
  time: PlainTime;
  local: PlainDateTime;
  tags: string[];
  nested: (i64 | null)[][];
  prices: decimal[];
  address: { street: string; numbers: number[] };
  absent: string | null;
}

const db = sqlite.open(":memory:");

async function users(): Promise<void> {
  await db.sql`create table users (id integer primary key, name text not null unique, state text not null, score real)`;
  const { rowsAffected, lastInsertId } = await db.sql`insert into users (name, state, score) values (${"Ana"}, ${"on"}, ${1.5})`.exec();
  show("insert", `${rowsAffected} ${lastInsertId}`);
  const rows = [{ name: "Luis", state: "off" }, { name: "Eva'; --", state: "on" }];
  const many = await sql`insert into users (name, state) ${sql.values(rows, ["name", "state"])}`
    .on(db)
    .exec();
  show("insert many", `${many.rowsAffected} ${many.lastInsertId}`);
  const all = await db.sql<User>`select * from users order by id`;
  for (const { id, name, state, score } of all) {
    show("user", `${id} ${name} ${state} ${score}`);
  }
  const one = await db.sql<User>`select * from users where name = ${"Eva'; --"}`.one();
  show("one", one.name);
  const nobody = await db.sql<User>`select * from users where id = ${99}`.maybeOne();
  show("nobody", String(nobody === undefined));
  const update = await db.sql`update users set score = 2 where id > ${1}`.exec();
  show("update", `${update.rowsAffected} ${update.lastInsertId ?? "-"}`);
  await db.sql`create table notes (id integer primary key, text text)`;
  const noted = [
    await db.sql`/* insert */ insert into notes (text) values (${"a"})`.exec(),
    await db.sql`with given (text) as (select '(insert') insert into notes (text) select text from given`.exec(),
    await db.sql`with given (id) as (select 1) update notes set text = 'insert' where id in (select id from given)`.exec(),
  ];
  show("notes", noted.map((one) => `${one.rowsAffected} ${one.lastInsertId ?? "-"}`).join());
  const none = await db.sql<User>`select id, name, state, score from users where ${false}`;
  show("empty", String(none.length));
}

async function pieces(): Promise<void> {
  const column = sql.id("name");
  const ids: i64[] = [1, 3];
  const conditions = [sql.fragment`id in ${sql.in(ids)}`, sql.fragment`state = ${"on"}`];
  const found = await db.sql<{ name: string }>`select ${column} from users where ${sql.join(conditions, sql.fragment` and `)} order by id`;
  show("pieces", found.map((row) => row.name).join(" "));
  const missing: i32[] = [];
  const nobody = await db.sql<{ name: string }>`select name from users where id in ${sql.in(missing)}`;
  show("in nothing", String(nobody.length));
  const all = await db.sql<{ name: string }>`select name from users where id not in ${sql.in(missing)}`;
  show("not in nothing", String(all.length));
  await failure("identifier", async () => sql.id("name; drop"));
  const none: { a: string }[] = [];
  await failure("no values", async () => sql.values(none, ["a"]));
}

async function types(): Promise<void> {
  const at = Timestamp.parse("2026-12-29T10:20:30.123456Z");
  const row = await db.sql<Everything>`select ${true} as flag, ${-7} as small,
    ${9007199254740993n} as huge, ${"9007199254740993"} as text, 9007199254740993 as large,
    ${0.1} as real, ${decimal.parse("12.50")} as exact, ${Bytes.from("ab")} as bytes,
    ${at} as at, ${new Date(5)} as date, ${new PlainDate(2024, 2, 29)} as day,
    ${new PlainTime(1, 2, 3)} as time, ${PlainDateTime.parse("2024-02-29T23:59:59.5")} as local,
    ${["a", "ñ"]} as tags, ${[[1, null], []]} as nested, ${[decimal.parse("0.10")]} as prices,
    ${'{"street":"Mayor","numbers":[1,2.5]}'} as address, ${null} as absent, 1 as extra`.one();
  show("flag", String(row.flag));
  show("small", String(row.small));
  show("large", String(row.large));
  show("real", String(row.real));
  show("exact", row.exact.toString());
  show("huge", String(row.huge));
  show("text", row.text);
  show("bytes", row.bytes.toHex());
  show("at", row.at.toString());
  show("date", row.date.toISOString());
  show("day", row.day.toString());
  show("time", row.time.toString());
  show("local", row.local.toString());
  show("tags", row.tags.join(" "));
  show("nested", row.nested.map((one) => `[${one.map((n) => String(n)).join(" ")}]`).join(" "));
  show("prices", row.prices.map((price) => price.toString()).join(" "));
  show("address", `${row.address.street} ${row.address.numbers.join(" ")}`);
  show("absent", String(row.absent));
  const limited = await db.sql<Limited>`select 9007199254740993 as id, ${"tea"} as name, 10 as units, 0.5 as rate`.one();
  show("limited", `${limited.id} ${limited.name} ${limited.units} ${limited.rate}`);
}

async function failures(): Promise<void> {
  await failure("no row", () => db.sql<User>`select * from users where id = 0`.one());
  await failure("many rows", () => db.sql<User>`select * from users`.one());
  await failure("missing column", async () => await db.sql<User>`select id, name from users`);
  await failure("null", async () => await db.sql<{ a: string }>`select null as a`);
  await failure("type", async () => await db.sql<{ a: i32 }>`select 3000000000 as a`);
  await failure("literal", async () =>
    await db.sql<User>`select id, name, 'x' as state, 1 as score from users`);
  await failure("limit", async () =>
    await db.sql<Limited>`select 1 as id, ${"tea"} as name, 11 as units, 0 as rate`);
  await failure("object", async () => await db.sql<{ a: { b: string } }>`select ${'{"b":1}'} as a`);
  await failure("no JSON", async () => await db.sql<{ a: { b: string } }>`select ${"{"} as a`);
  await failure("syntax", async () => await db.sql`selec 1`);
  try {
    await db.sql`insert into users (name, state) values (${"Ana"}, ${"on"})`;
  } catch (error) {
    if (error instanceof SqlError) {
      show("unique", `${error.code} ${error.sqlState} ${error.constraint}`);
    }
  }
  await failure("no default database", async () => await sql`select 1`);
  useDatabase(db);
  const { one } = await sql<{ one: i32 }>`select 1 as one`.one();
  show("default database", String(one));
}

async function streaming(): Promise<void> {
  await db.sql`create table numbers as with recursive n(i) as (select 1 union all select i + 1 from n where i < 1000) select i from n`;
  let sum: i64 = 0;
  for await (const { i } of db.sql<{ i: i64 }>`select i from numbers order by i`.stream()) {
    sum += i;
  }
  let first: i64 = 0;
  for await (const { i } of db.sql<{ i: i64 }>`select i from numbers order by i`.stream()) {
    first = i;
    break;
  }
  // The connection of a stream that never started is free again: SQLite has no other.
  await failure("stream that fails", async () => {
    for await (const { i } of db.sql<{ i: i64 }>`select i from missing`.stream()) {
      first = i;
    }
  });
  const { idle, waiting } = db.stats();
  show("stream", `${sum} ${first} ${idle} ${waiting}`);
}

export async function run(): Promise<string> {
  await users();
  await pieces();
  await types();
  await failures();
  await streaming();
  await db.close();
  await failure("closed", async () => await db.sql`select 1`);
  return lines.join("\n");
}
