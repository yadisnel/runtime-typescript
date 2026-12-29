// The exports of `rt:postgres` as its contracts declare them, for the programs of the suites until `std/postgres` exists.

import type { TlsClientOptions } from "rt:net";
import type { Database, SqlQuery, SqlValue } from "rt:sql";
import type { Duration } from "rt:time";

export declare const postgres: {
  connect(url: string, options?: PgOptions): Database;
  listen(channel: string, options?: { database?: Database }): AsyncIterable<{ channel: string; payload: string }>;
  notify(channel: string, payload: string): Promise<void>;
  copyFrom(table: string, columns: string[], rows: AsyncIterable<SqlValue[]> | Iterable<SqlValue[]>): Promise<i64>;
  copyTo<Row>(query: SqlQuery<Row>): AsyncIterable<Row>;
};

// What the contracts name and do not declare.

export interface PgOptions {
  min?: i32;
  max?: i32;
  idleTimeout?: Duration;
  connectTimeout?: Duration;
  statementTimeout?: Duration;
  applicationName?: string;
  tls?: boolean | TlsClientOptions;
}
