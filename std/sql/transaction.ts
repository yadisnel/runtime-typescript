// The transactions of `rt:sql`.

import type { Call } from "../lang/calls.ts";
import { answered, SCRIPT, sqlCall } from "./calls.ts";
import type { Connections } from "./connections.ts";
import type { Database } from "./database.ts";
import { SqlError } from "./errors.ts";
import { type Dialect, SqlFragment, type SqlValue } from "./fragment.ts";
import { SqlQuery } from "./query.ts";
import { type Runner, runnerOf, type Session, setRunner, withConnection } from "./runner.ts";
import { observed } from "./telemetry.ts";

/** The isolation of a transaction, and how many times it starts again. */
export interface TransactionOptions {
  isolation?: "read committed" | "repeatable read" | "serializable";
  readOnly?: boolean;
  /** How many times it starts again when the database could not put it in an order with others. */
  retries?: i32;
}

const RETRIES: i32 = 3;
/** The order of the transactions failed, and two of them waited for each other. */
const TRY_AGAIN = ["40001", "40P01"];

function scriptCall(connection: i64, text: string): Call {
  return sqlCall(SCRIPT).number(connection).text(text);
}

/** The connection of a transaction, whose queries go one after another. */
class Lane implements Runner {
  readonly dialect: Dialect;
  database: string;
  readonly #connection: i64;
  #last: Promise<void> = Promise.resolve();
  #isOpen = true;
  #savepoints = 0;

  constructor(connections: Connections, connection: i64) {
    this.dialect = connections.dialect;
    this.database = connections.database;
    this.#connection = connection;
  }

  async session(): Promise<Session> {
    this.#check();
    return { connection: this.#connection, enter: () => this.enter(), end: () => {} };
  }

  #check(): void {
    if (!this.#isOpen) {
      throw new SqlError("the transaction ended", "ERR_SQL_CLOSED");
    }
  }

  async enter(): Promise<() => void> {
    this.#check();
    const before = this.#last;
    let leave = (): void => {};
    this.#last = new Promise((done) => {
      leave = done;
    });
    await before;
    return leave;
  }

  /** Runs `text`, which the metrics call `statement`. */
  async script(text: string, statement: string = text): Promise<void> {
    const leave = await this.enter();
    try {
      const call = await observed(this.dialect, this.database, statement, () =>
        answered(scriptCall(this.#connection, text)));
      call.end();
    } finally {
      leave();
    }
  }

  /** Waits for the queries that nobody waited for, and takes no more. */
  async finish(text: string): Promise<void> {
    const last = this.script(text);
    this.#isOpen = false;
    await last;
  }

  nextSavepoint(): string {
    this.#savepoints += 1;
    return `rt_${this.#savepoints}`;
  }
}

/** Runs the statements of `text` in a connection of a database, or in that of a transaction. */
export async function scriptIn(owner: Database | Transaction, text: string): Promise<void> {
  await withConnection(runnerOf(owner), async (connection) => {
    (await answered(scriptCall(connection, text))).end();
  });
}

/**
 * The queries of a transaction.
 * @example
 * ```ts
 * async function add(tx: Transaction, names: string[]): Promise<void> {
 *   for (const name of names) {
 *     await tx.sql`insert into users (name) values (${name})`.exec();
 *   }
 * }
 * ```
 */
export class Transaction {
  readonly #lane: Lane;

  constructor(lane: Lane) {
    this.#lane = lane;
    setRunner(this, lane);
  }

  sql<Row = void>(strings: TemplateStringsArray, ...values: SqlValue[]): SqlQuery<Row> {
    return new SqlQuery<Row>(SqlFragment.ofTemplate(strings, values), () => this.#lane);
  }

  /** Runs `f`; when it throws, only what it did is undone. */
  async savepoint<T>(f: (tx: Transaction) => Promise<T>): Promise<T> {
    const name = this.#lane.nextSavepoint();
    await this.#lane.script(`savepoint ${name}`, "savepoint");
    try {
      const result = await f(this);
      await this.#lane.script(`release savepoint ${name}`, "release savepoint");
      return result;
    } catch (error) {
      throw await this.#undone(name, error);
    }
  }

  /** Undoes what came after the savepoint `name`, which `error` ended, and gives the error to throw. */
  async #undone(name: string, error: unknown): Promise<unknown> {
    try {
      await this.#lane.script(`rollback to savepoint ${name}`, "rollback to savepoint");
      await this.#lane.script(`release savepoint ${name}`, "release savepoint");
      return error;
    } catch (second) {
      // A deadlock in MySQL ends the whole transaction, and its savepoints with it: the first error says to try again.
      return error instanceof Error ? error : second;
    }
  }
}

function modeOf(options: TransactionOptions): string[] {
  const isolation = options.isolation === undefined ? [] : [`isolation level ${options.isolation}`];
  return options.readOnly === true ? [...isolation, "read only"] : isolation;
}

/** The statements that start a transaction. */
function beginning(dialect: Dialect, options: TransactionOptions): string {
  if (dialect === "sqlite") {
    // Its transactions are always serializable. One that writes takes the lock first: later it could not wait for it.
    return options.readOnly === true ? "begin" : "begin immediate";
  }
  const mode = modeOf(options).join(", ");
  if (dialect === "postgres" || mode === "") {
    return `start transaction ${mode}`.trimEnd();
  }
  return `set transaction ${mode}; start transaction`;
}

/** Undoes the transaction that `error` ended, and gives the error to throw. */
async function undone(lane: Lane, error: unknown): Promise<unknown> {
  try {
    await lane.finish("rollback");
    return error;
  } catch (second) {
    // The connection closes when its pool gets it. SQLite and a lost connection have no transaction by now.
    return error instanceof Error ? error : second;
  }
}

async function attempt<T>(
  connections: Connections,
  connection: i64,
  f: (tx: Transaction) => Promise<T>,
  options: TransactionOptions,
): Promise<T> {
  const lane = new Lane(connections, connection);
  await lane.script(beginning(connections.dialect, options));
  try {
    const result = await f(new Transaction(lane));
    await lane.finish("commit");
    return result;
  } catch (error) {
    throw await undone(lane, error);
  }
}

function canRetry(error: unknown): boolean {
  return error instanceof SqlError && TRY_AGAIN.includes(error.sqlState ?? "");
}

export async function transact<T>(
  connections: Connections,
  f: (tx: Transaction) => Promise<T>,
  options: TransactionOptions = {},
): Promise<T> {
  const retries = options.retries ?? RETRIES;
  for (let made = 0;; made += 1) {
    const connection = await connections.acquire();
    try {
      return await attempt(connections, connection, f, options);
    } catch (error) {
      if (made >= retries || !canRetry(error)) {
        throw error;
      }
    } finally {
      connections.release(connection);
    }
  }
}
