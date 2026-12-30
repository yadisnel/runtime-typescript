// The databases of `rt:sql` (036 FR-004).

import type { RecordStore } from "../auth/records.ts";
import { Connections, type PoolStats } from "./connections.ts";
import { SqlError } from "./errors.ts";
import { SqlFragment, type SqlValue } from "./fragment.ts";
import { SqlQuery } from "./query.ts";
import { SqlRecords } from "./records.ts";
import { runnerOf, setRunner } from "./runner.ts";
import { transact, type Transaction, type TransactionOptions } from "./transaction.ts";

/** The name of `[database]` of `rt.toml`. */
const DEFAULT = "default";

export class Database {
  readonly #connections: Connections;

  constructor(connections: Connections) {
    this.#connections = connections;
    setRunner(this, connections);
  }

  sql<Row = void>(strings: TemplateStringsArray, ...values: SqlValue[]): SqlQuery<Row> {
    return new SqlQuery<Row>(SqlFragment.ofTemplate(strings, values), () => this.#connections);
  }

  /** Commits when `f` ends, and undoes everything when it throws. */
  async transaction<T>(f: (tx: Transaction) => Promise<T>, options?: TransactionOptions): Promise<
    T
  > {
    return await transact(this.#connections, f, options);
  }

  /** Closes the connections; those in use close when they end. */
  async close(): Promise<void> {
    this.#connections.close();
  }

  stats(): PoolStats {
    return this.#connections.stats();
  }

  records$(use: string): RecordStore {
    return new SqlRecords(this, use);
  }
}

const databases = new Map<string, Database>();

/** Makes `db` the database of `sql`, or the one that `database(name)` gives. */
export function useDatabase(db: Database, name?: string): void {
  runnerOf(db).database = name ?? DEFAULT;
  databases.set(name ?? DEFAULT, db);
}

/** Whether `sql` has a database. */
export function hasDatabase(): boolean {
  return databases.has(DEFAULT);
}

export function database(name?: string): Database {
  const found = databases.get(name ?? DEFAULT);
  if (found === undefined) {
    const section = name === undefined ? "[database]" : `[database.${name}]`;
    throw new SqlError(`there is no database for ${section}`, "ERR_SQL_DATABASE");
  }
  return found;
}

export async function transaction<T>(
  f: (tx: Transaction) => Promise<T>,
  options?: TransactionOptions,
): Promise<T> {
  return await database().transaction(f, options);
}
