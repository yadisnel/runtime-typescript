// The databases of a server (036 FR-007, FR-008): what `rt:postgres` and `rt:mysql` share.

import type { TlsClientOptions } from "../net/mod.ts";
import { withOptions } from "../net/tls.ts";
import { i64 } from "../num/convert.ts";
import type { Duration } from "../time/duration.ts";
import { answeredNow, OPEN_SERVER, sqlCall } from "./calls.ts";
import { Connections } from "./connections.ts";
import { Database } from "./database.ts";

export interface ServerOptions {
  /** How many connections a core keeps when nobody uses them. */
  min?: i32;
  /** How many connections a core has at most. */
  max?: i32;
  /** How long a connection above `min` waits for a use before it closes. */
  idleTimeout?: Duration;
  connectTimeout?: Duration;
  tls?: boolean | TlsClientOptions;
}

/** What only PostgreSQL has. */
interface SessionOptions extends ServerOptions {
  statementTimeout?: Duration;
  applicationName?: string;
}

/** What `crates/rt-std-sql` reads as an option that nobody gave. */
const NONE: i64 = -1;
const TLS_OF_ADDRESS: i64 = 0;
const NO_TLS: i64 = 1;
const TLS: i64 = 2;
const TLS_WITH_OPTIONS: i64 = 3;

function count(given: i32 | undefined): i64 {
  return given === undefined ? NONE : i64(given);
}

function millis(given: Duration | undefined): i64 {
  return given === undefined ? NONE : i64(given.totalMillis());
}

/** The database of an address. A connection opens with the first query. */
export function openServer(
  dialect: "postgres" | "mysql",
  url: string,
  options: SessionOptions,
): Database {
  const call = sqlCall(OPEN_SERVER)
    .flag(dialect === "mysql")
    .text(url)
    .text(options.applicationName ?? "")
    .number(count(options.min))
    .number(count(options.max))
    .number(millis(options.idleTimeout))
    .number(millis(options.connectTimeout))
    .number(millis(options.statementTimeout));
  const { tls } = options;
  if (tls === undefined) {
    call.number(TLS_OF_ADDRESS);
  } else if (typeof tls === "boolean") {
    call.number(tls ? TLS : NO_TLS);
  } else {
    withOptions(call.number(TLS_WITH_OPTIONS), tls);
  }
  answeredNow(call);
  const id = call.numberAt(0);
  call.end();
  return new Database(new Connections(dialect, id));
}
