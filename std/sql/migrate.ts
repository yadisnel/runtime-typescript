// The migrations of a database (036 FR-006).

import { terminalWrite } from "../cli/native.ts";
import { readDir } from "../fs/dir.ts";
import { exists, readText } from "../fs/file.ts";
import { join } from "../fs/path.ts";
import { Database, database, hasDatabase } from "./database.ts";
import { SqlError } from "./errors.ts";
import type { Dialect } from "./fragment.ts";
import { type Applied, type Migration, migrationsOf, type Step, stepsTo } from "./migrations.ts";
import { runnerOf } from "./runner.ts";
import { scriptIn, type Transaction } from "./transaction.ts";

const FOLDER = "migrations";
const STDERR: i64 = 2;
// The numbers of `Migrations` in `crates/rt-abi/src/lifecycle.rs`.
const ALWAYS: i64 = 1;
const IF_ANY: i64 = 2;
/** A year. MariaDB takes no negative time as an endless one, as MySQL does: it answers null and gives no lock. */
const LOCK_SECONDS: i64 = 31_536_000;

/** What `migrate` did. */
export interface MigrationReport {
  /** The names of those that ran, in their order. */
  applied: string[];
  /** The names of those that were undone, in their order. */
  undone: string[];
}

/** A migration, and whether the database has it. */
export interface MigrationInfo {
  /** `0001_users` */
  name: string;
  applied: boolean;
}

interface Counted {
  count: i64;
}

interface Locked {
  locked: i64 | null;
}

function nameOf(migration: Migration): string {
  return `${migration.version}_${migration.name}`;
}

async function readMigrations(folder: string): Promise<Migration[]> {
  const files: [string, string][] = [];
  for await (const entry of readDir(folder)) {
    if (entry.name.endsWith(".sql")) {
      files.push([entry.name, await readText(join(folder, entry.name))]);
    }
  }
  return migrationsOf(files);
}

/** Makes the others that run migrations wait until the transaction ends. */
async function lock(tx: Transaction, dialect: Dialect): Promise<void> {
  if (dialect === "postgres") {
    await tx.sql`select pg_advisory_xact_lock(hashtext('rt_migrations'))`;
  } else if (dialect === "mysql") {
    // It belongs to the connection: a statement of the schema ends a transaction in MySQL.
    const { locked } = await tx.sql<
      Locked
    >`select get_lock('rt_migrations', ${LOCK_SECONDS}) as locked`.one();
    if (locked !== 1) {
      throw new SqlError("the database gives no lock for its migrations", "ERR_SQL_QUERY");
    }
  }
}

async function unlock(tx: Transaction, dialect: Dialect): Promise<void> {
  if (dialect === "mysql") {
    await tx.sql`select release_lock('rt_migrations')`;
  }
}

async function hasTable(tx: Transaction, dialect: Dialect): Promise<boolean> {
  const question = dialect === "sqlite"
    ? tx.sql<
        Counted
      >`select count(*) as count from sqlite_master where type = 'table' and name = 'rt_migrations'`
    : dialect === "mysql"
    ? tx.sql<
        Counted
      >`select count(*) as count from information_schema.tables where table_schema = database() and table_name = 'rt_migrations'`
    : tx.sql<
        Counted
      >`select count(*) as count from information_schema.tables where table_schema = current_schema() and table_name = 'rt_migrations'`;
  const { count } = await question.one();
  return count > 0;
}

async function appliedIn(tx: Transaction, dialect: Dialect): Promise<Applied[]> {
  return await hasTable(tx, dialect)
    ? await tx.sql<Applied>`select version, name, checksum from rt_migrations`
    : [];
}

async function createTable(tx: Transaction): Promise<void> {
  await tx.sql`create table if not exists rt_migrations (version varchar(64) primary key, name varchar(255) not null, checksum varchar(64) not null, applied_at timestamp default current_timestamp)`;
}

async function runStep(tx: Transaction, { migration, isDown }: Step): Promise<void> {
  const { version, name, checksum } = migration;
  if (isDown) {
    await scriptIn(tx, migration.down ?? "");
    await tx.sql`delete from rt_migrations where version = ${version}`;
  } else {
    await scriptIn(tx, migration.up);
    await tx.sql`insert into rt_migrations (version, name, checksum) values (${version}, ${name}, ${checksum})`;
  }
}

/** Runs the next step, and gives nothing when there is none left. Another core may have run some. */
async function runNext(
  db: Database,
  migrations: readonly Migration[],
  target: string | undefined,
): Promise<Step | undefined> {
  const { dialect } = runnerOf(db);
  return await db.transaction(async (tx) => {
    await lock(tx, dialect);
    try {
      await createTable(tx);
      const [next] = stepsTo(migrations, await appliedIn(tx, dialect), target);
      if (next !== undefined) {
        await runStep(tx, next);
      }
      return next;
    } finally {
      await unlock(tx, dialect);
    }
  });
}

function reportOf(steps: readonly Step[]): MigrationReport {
  const namesOf = (isDown: boolean): string[] =>
    steps.filter((step) => step.isDown === isDown).map((step) => nameOf(step.migration));
  return { applied: namesOf(false), undone: namesOf(true) };
}

async function readApplied(db: Database): Promise<Applied[]> {
  const { dialect } = runnerOf(db);
  return await db.transaction((tx) => appliedIn(tx, dialect), { readOnly: true });
}

/** The database that the options name, or the one they have. */
function chosen(given: string | Database | undefined): Database {
  return given instanceof Database ? given : database(given);
}

/**
 * Applies the migrations of a folder that the database does not have yet.
 * @example
 * ```ts
 * async function prepare(): Promise<void> {
 *   await migrate({ dir: "migrations" });
 * }
 * ```
 */
export async function migrate(
  options: { dir?: string; database?: string | Database; target?: string; dryRun?: boolean } = {},
): Promise<MigrationReport> {
  const { dir = FOLDER, target, dryRun = false } = options;
  const db = chosen(options.database);
  const migrations = await readMigrations(dir);
  if (dryRun) {
    return reportOf(stepsTo(migrations, await readApplied(db), target));
  }
  const steps: Step[] = [];
  while (true) {
    const step = await runNext(db, migrations, target);
    if (step === undefined) {
      return reportOf(steps);
    }
    steps.push(step);
  }
}

/**
 * Each migration of a folder, and whether the database has it.
 * @example
 * ```ts
 * async function howMany(): Promise<number> {
 *   return (await migrationStatus()).length;
 * }
 * ```
 */
export async function migrationStatus(
  options: { dir?: string; database?: string | Database } = {},
): Promise<MigrationInfo[]> {
  const migrations = await readMigrations(options.dir ?? FOLDER);
  const applied = await readApplied(chosen(options.database));
  const versions = new Set(applied.map((row) => BigInt(row.version)));
  return migrations.map((one) => ({
    name: nameOf(one),
    applied: versions.has(BigInt(one.version)),
  }));
}

/**
 * Runs the migrations of the default database when a server starts: with `migrate = true` in `[database]`, and in a
 * development build when there are some (054 FR-002, 041 FR-009).
 */
export async function migrateAtStart(asked: i64): Promise<void> {
  const runs = asked === ALWAYS || (asked === IF_ANY && hasDatabase() && await exists(FOLDER));
  if (!runs) {
    return;
  }
  const { applied } = await migrate();
  terminalWrite(STDERR, applied.map((name) => `migrated ${name}\n`).join(""));
}
