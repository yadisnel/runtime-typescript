// The runs of the jobs between the processes that share a database: `[jobs] leader = "database"`.
// @internal

import { shared } from "../core/as_core.ts";
import { lead, type Stored } from "../jobs/leader.ts";
import { type Database, database } from "../sql/database.ts";
import { runnerOf } from "../sql/runner.ts";

interface Line {
  run: string;
}

let made: Promise<void> | undefined;

async function makeTables(db: Database): Promise<void> {
  try {
    await createTables(db);
  } catch (error) {
    made = undefined;
    throw error;
  }
}

async function createTables(db: Database): Promise<void> {
  await db.sql`create table if not exists rt_jobs (job varchar(255) primary key, revision bigint not null, state text not null)`;
  await db.sql`create table if not exists rt_job_runs (job varchar(255) not null, place bigint not null, run text not null, primary key (job, place))`;
}

/** The database with its tables. When they cannot be made, the next call tries again. */
async function ready(): Promise<Database> {
  const db = database();
  made ??= shared(() => makeTables(db));
  await made;
  return db;
}

lead({
  read: async (job) => {
    const db = await ready();
    return await db.sql<Stored>`select state, revision from rt_jobs where job = ${job}`.maybeOne();
  },
  write: async (job, state, revision) => {
    const db = await ready();
    const query = revision > 0
      ? db.sql`update rt_jobs set state = ${state}, revision = revision + 1 where job = ${job} and revision = ${revision}`
      : runnerOf(db).dialect === "mysql"
      ? db.sql`insert ignore into rt_jobs (job, revision, state) values (${job}, 1, ${state})`
      : db.sql`insert into rt_jobs (job, revision, state) values (${job}, 1, ${state}) on conflict do nothing`;
    return (await query.exec()).rowsAffected === 1;
  },
  record: async (job, place, line) => {
    const db = await ready();
    await db.transaction(async (tx) => {
      await tx.sql`delete from rt_job_runs where job = ${job} and place = ${place}`;
      await tx.sql`insert into rt_job_runs (job, place, run) values (${job}, ${place}, ${line})`;
    });
  },
  line: async (job, place) => {
    const db = await ready();
    const query = db.sql<Line>`select run from rt_job_runs where job = ${job} and place = ${place}`;
    return (await query.maybeOne())?.run;
  },
});
