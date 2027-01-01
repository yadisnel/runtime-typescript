// The exports of `rt:sqlite` as its contracts declare them, for the programs of the suites that have no `std`.

import type { HashMap } from "rt:collections";
import type { Database } from "rt:sql";
import type { Duration } from "rt:time";

export declare const sqlite: {
  open(path: string, options?: { readOnly?: boolean; create?: boolean; busyTimeout?: Duration; pragmas?: HashMap<string, string> }): Database;
  backup(db: Database, toPath: string): Promise<void>;
};
