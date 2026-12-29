// The pool of a database of PostgreSQL (036 FR-007).

import { Connections } from "../sql/connections.ts";
import type { Database } from "../sql/database.ts";
import { SqlError } from "../sql/errors.ts";
import { SqlFragment } from "../sql/fragment.ts";
import { type Runner, runnerOf } from "../sql/runner.ts";

export function checked(runner: Runner): Runner {
  if (runner.dialect !== "postgres") {
    throw new SqlError("only PostgreSQL has COPY and LISTEN", "ERR_SQL_DATABASE");
  }
  return runner;
}

export function poolOf(db: Database): Connections {
  const runner = checked(runnerOf(db));
  if (!(runner instanceof Connections)) {
    throw new SqlError("a transaction does not listen", "ERR_SQL_DATABASE");
  }
  return runner;
}

/** A name between its quotation marks. */
export function quoted(name: string): string {
  return SqlFragment.ofName(name).render("postgres").text;
}
