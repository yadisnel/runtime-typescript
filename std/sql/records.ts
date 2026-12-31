// The sessions and the magic links that wait in a database.
import type { RecordStore } from "../auth/records.ts";
import { i64 } from "../num/convert.ts";
import type { Duration } from "../time/duration.ts";
import type { Database } from "./database.ts";
import { runnerOf } from "./runner.ts";

/** How long the records that have ended may stay in the table. */
const SWEEP = 60_000;

interface Row {
  content: string;
}

export class SqlRecords implements RecordStore {
  readonly #db: Database;
  readonly #use: string;
  #isMade = false;
  #swept = 0;

  constructor(db: Database, use: string) {
    this.#db = db;
    this.#use = use;
  }

  async load(name: string): Promise<string | null> {
    const db = await this.#ready();
    const query = db.sql<Row>`select content from rt_records where kind = ${this.#use} and name = ${name} and expires > ${now()}`;
    return (await query.maybeOne())?.content ?? null;
  }

  async save(name: string, record: string, ttl: Duration): Promise<void> {
    const db = await this.#ready();
    await this.#sweep(db);
    const expires = endOf(ttl);
    const query = runnerOf(db).dialect === "mysql"
      ? db.sql`insert into rt_records (kind, name, content, expires) values (${this.#use}, ${name}, ${record}, ${expires}) on duplicate key update content = values(content), expires = values(expires)`
      : db.sql`insert into rt_records (kind, name, content, expires) values (${this.#use}, ${name}, ${record}, ${expires}) on conflict (kind, name) do update set content = excluded.content, expires = excluded.expires`;
    await query.exec();
  }

  async renew(name: string, record: string, ttl: Duration): Promise<boolean> {
    const db = await this.#ready();
    const { rowsAffected } = await db.sql`update rt_records set content = ${record}, expires = ${endOf(ttl)} where kind = ${this.#use} and name = ${name} and expires > ${now()}`.exec();
    return rowsAffected === 1;
  }

  async remove(name: string): Promise<void> {
    await this.#removed(name);
  }

  async take(name: string): Promise<string | null> {
    const record = await this.load(name);
    // Of two that read it, only one takes the row out.
    return record !== null && await this.#removed(name) ? record : null;
  }

  async #removed(name: string): Promise<boolean> {
    const db = await this.#ready();
    const { rowsAffected } = await db.sql`delete from rt_records where kind = ${this.#use} and name = ${name}`.exec();
    return rowsAffected === 1;
  }

  /** Takes out, now and then, the records that have ended. */
  async #sweep(db: Database): Promise<void> {
    const time = Date.now();
    if (time - this.#swept < SWEEP) {
      return;
    }
    this.#swept = time;
    await db.sql`delete from rt_records where kind = ${this.#use} and expires <= ${now()}`.exec();
  }

  /**
   * The database with its table. No request waits for the one that makes it: the operations of a request end with it, and
   * the others would wait forever.
   */
  async #ready(): Promise<Database> {
    if (!this.#isMade) {
      try {
        await makeTable(this.#db);
      } catch {
        // PostgreSQL refuses one of two that make it at once. The second time it is there, or the error is another one.
        await makeTable(this.#db);
      }
      this.#isMade = true;
    }
    return this.#db;
  }
}

function now(): i64 {
  return i64(Date.now());
}

function endOf(ttl: Duration): i64 {
  return now() + i64(Math.ceil(ttl.totalMillis()));
}

async function makeTable(db: Database): Promise<void> {
  // The `text` of MySQL has 64 KiB at most.
  const query = runnerOf(db).dialect === "mysql"
    ? db.sql`create table if not exists rt_records (kind varchar(64) not null, name varchar(191) not null, content mediumtext not null, expires bigint not null, primary key (kind, name))`
    : db.sql`create table if not exists rt_records (kind varchar(64) not null, name varchar(191) not null, content text not null, expires bigint not null, primary key (kind, name))`;
  await query.exec();
}
