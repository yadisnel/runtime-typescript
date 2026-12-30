// What runs the queries of `rt:sql` (036): a database, whose queries take any connection, or a transaction, which has its
// own.

import { SqlError } from "./errors.ts";
import type { Dialect } from "./fragment.ts";

/** The use of a connection. */
export interface Session {
  readonly connection: i64;
  /** Waits until nothing else uses the connection, and gives what lets the next one use it. */
  enter(): Promise<() => void>;
  /** Gives the connection back. */
  end(): void;
}

export interface Runner {
  readonly dialect: Dialect;
  /** The name that `useDatabase` gave it, for the metrics. */
  database: string;
  session(): Promise<Session>;
}

/** The runner of each database and of each transaction, which have no method for it. */
const runners = new WeakMap<object, Runner>();

export function setRunner(owner: object, runner: Runner): void {
  runners.set(owner, runner);
}

export function runnerOf(owner: object): Runner {
  const runner = runners.get(owner);
  if (runner === undefined) {
    throw new SqlError("this is no database of rt:sql", "ERR_SQL_DATABASE");
  }
  return runner;
}

/** Runs `use` when nothing else uses the connection of `session`. */
export async function inTurn<T>(session: Session, use: () => Promise<T>): Promise<T> {
  const leave = await session.enter();
  try {
    return await use();
  } finally {
    leave();
  }
}

/** Runs `use` with a connection of `runner` that nobody else uses. */
export async function withConnection<T>(
  runner: Runner,
  use: (connection: i64) => Promise<T>,
): Promise<T> {
  const session = await runner.session();
  try {
    return await inTurn(session, () => use(session.connection));
  } finally {
    session.end();
  }
}
