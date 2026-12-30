// The connections of a core to a database (036 FR-004): the pool is that of `crates/rt-std-sql`, and who waits for a
// connection waits here.

import type { Call } from "../lang/calls.ts";
import { i32 } from "../num/convert.ts";
import { throwIfLeft } from "../web/left.ts";
import {
  ACQUIRE,
  answered,
  answeredNow,
  CANCEL,
  CLOSE,
  CONNECT,
  DISCARD,
  RELEASE,
  sqlCall,
  STATS,
  WAIT,
} from "./calls.ts";
import { SqlError } from "./errors.ts";
import type { Dialect } from "./fragment.ts";
import type { Runner, Session } from "./runner.ts";
import { countFree, waited } from "./telemetry.ts";

/** What `ACQUIRE` gives first: a connection, the place for another one, or a ticket. */
const HAS_ONE: i64 = 0;
const OPENS: i64 = 1;
/** What `RELEASE` gives first: nobody waited, or somebody gets the connection or its place. */
const NOBODY: i64 = 0;
const GIVES: i64 = 1;

/** Those of this core. */
export interface PoolStats {
  /** The connections, with those that are opening. */
  open: i32;
  /** Those that nobody uses. */
  idle: i32;
  /** How many wait for one. */
  waiting: i32;
  /** How many times somebody got one. */
  acquired: i64;
}

/** Someone who waits for a connection with a call, which whoever has something for it cancels. */
class Waiter {
  readonly call: Call = sqlCall(WAIT);
  /** Without a connection, there is a place to open one. */
  given: { readonly connection: i64 | null } | undefined;

  give(connection: i64 | null): void {
    this.given = { connection };
    this.call.cancel();
  }
}

function closedError(): SqlError {
  return new SqlError("the database is closed", "ERR_SQL_CLOSED");
}

export class Connections implements Runner {
  readonly dialect: Dialect;
  database = "";
  readonly #id: i64;
  readonly #waiters = new Map<i64, Waiter>();

  constructor(dialect: Dialect, id: i64) {
    this.dialect = dialect;
    this.#id = id;
  }

  async session(): Promise<Session> {
    const connection = await this.acquire();
    return {
      connection,
      enter: async () => () => {},
      end: () => {
        this.release(connection);
      },
    };
  }

  async acquire(): Promise<i64> {
    const call = answeredNow(sqlCall(ACQUIRE).number(this.#id));
    const [kind, value] = [call.numberAt(0), call.numberAt(1)];
    call.end();
    if (kind === HAS_ONE) {
      countFree(this.database);
      return value;
    }
    return await waited(this.database, async () =>
      kind === OPENS ? await this.#connect() : await this.#waited(value));
  }

  release(connection: i64): void {
    this.#pass(sqlCall(RELEASE).number(this.#id).number(connection));
  }

  /** Opens a connection that is of no pool. Who asks for it closes it with `LEAVE`. */
  async dedicated(): Promise<i64> {
    const call = await answered(sqlCall(CONNECT).number(this.#id));
    const connection = call.numberAt(0);
    call.end();
    return connection;
  }

  async #connect(): Promise<i64> {
    try {
      return await this.dedicated();
    } catch (error) {
      this.#pass(sqlCall(DISCARD).number(this.#id));
      throw error;
    }
  }

  async #waited(ticket: i64): Promise<i64> {
    const waiter = new Waiter();
    this.#waiters.set(ticket, waiter);
    await waiter.call.start();
    const { call, given } = waiter;
    if (given === undefined) {
      // The database is closed, or nobody waits for the request any more.
      this.#waiters.delete(ticket);
      answeredNow(sqlCall(CANCEL).number(this.#id).number(ticket)).end();
      throwIfLeft(call);
      call.end();
      throw closedError();
    }
    call.end();
    return given.connection ?? await this.#connect();
  }

  /** Runs a call that frees a connection or a place, which goes to the one who waited the longest. */
  #pass(call: Call): void {
    answeredNow(call);
    const [kind, ticket, connection] = [call.numberAt(0), call.numberAt(1), call.numberAt(2)];
    call.end();
    const waiter = this.#waiters.get(ticket);
    if (kind !== NOBODY && waiter !== undefined) {
      this.#waiters.delete(ticket);
      waiter.give(kind === GIVES ? connection : null);
    }
  }

  /** Closes the free connections; those in use close when they end. */
  close(): void {
    answeredNow(sqlCall(CLOSE).number(this.#id)).end();
    const waiters = [...this.#waiters.values()];
    this.#waiters.clear();
    for (const waiter of waiters) {
      waiter.call.cancel();
    }
  }

  stats(): PoolStats {
    const call = answeredNow(sqlCall(STATS).number(this.#id));
    const stats = {
      open: i32(call.numberAt(0)),
      idle: i32(call.numberAt(1)),
      waiting: i32(call.numberAt(2)),
      acquired: call.numberAt(3),
    };
    call.end();
    return stats;
  }
}
