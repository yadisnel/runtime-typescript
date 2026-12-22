// The exports of `rt:mysql` as its contracts declare them, for the programs of the suites until `std/mysql` exists.

import type { Database } from "rt:sql";
import type { Duration } from "rt:time";

export declare const mysql: {
  connect(url: string, options?: MySqlOptions): Database;
};

// What the contracts name and do not declare.

export interface MySqlOptions { maxConnections?: i32; connectTimeout?: Duration; tls?: boolean }
