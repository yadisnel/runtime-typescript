// The metrics and the spans of `rt:sql`, with the names of OpenTelemetry for databases.

import { HashMap } from "../collections/mod.ts";
import { metrics } from "../metrics/metrics.ts";
import { inChild } from "../trace/child.ts";
import type { Dialect } from "./fragment.ts";

/** The statements of a core with numbers of their own. A name that a program chooses while it runs makes another one. */
const MOST_STATEMENTS = 500;
/** The texts whose statement a core remembers. */
const MOST_TEXTS = 2_000;
const OTHER = "other";
const SYSTEMS = { postgres: "postgresql", mysql: "mysql", sqlite: "sqlite" };

const labels = ["database", "statement"];
const total = metrics.counter("rt_sql_queries_total", "Queries sent to a database", { labels });
const failures = metrics.counter("rt_sql_errors_total", "Queries that failed", { labels });
const time = metrics.histogram("rt_sql_query_duration_seconds", "Time of a query", { labels });
const waits = metrics.histogram(
  "rt_sql_pool_wait_seconds",
  "Time until a connection was free or open",
  { labels: ["database"] },
);

const known = new Map<string, Known>();
const statements = new Set<string>();

/** The statement of a text, and how the metrics call it. */
interface Known {
  readonly statement: string;
  readonly label: string;
}

/**
 * The statement of a text: every parameter is `?`, and a list has one, so that its length makes no other statement. The
 * values are no part of the text.
 */
function statementOf(text: string): Known {
  const own = known.get(text);
  if (own !== undefined) {
    return own;
  }
  const statement = text
    .replace(/\$\d+/g, "?")
    .replace(/\s+/g, " ")
    .trim()
    .replace(/\?(?:, ?\?)+/g, "?")
    .replace(/\(\?\)(?:, ?\(\?\))+/g, "(?)");
  if (statements.size < MOST_STATEMENTS) {
    statements.add(statement);
  }
  const made = { statement, label: statements.has(statement) ? statement : OTHER };
  if (known.size < MOST_TEXTS) {
    known.set(text, made);
  }
  return made;
}

/** Runs a query with the text `text` in the database called `database`. */
export async function observed<T>(
  dialect: Dialect,
  database: string,
  text: string,
  run: () => Promise<T>,
): Promise<T> {
  const { statement, label } = statementOf(text);
  const name = (statement.split(" ")[0] ?? "").toUpperCase();
  const of = new HashMap([["database", database], ["statement", label]]);
  total.inc(1, of);
  try {
    return await time.time(
      async () =>
        await inChild(
          name,
          "client",
          [
            ["db.system.name", SYSTEMS[dialect]],
            ["db.operation.name", name],
            ["db.query.text", statement],
          ],
          run,
        ),
      of,
    );
  } catch (error) {
    failures.inc(1, of);
    throw error;
  }
}

/** Counts a connection that was free. */
export function countFree(database: string): void {
  waits.observe(0, new HashMap([["database", database]]));
}

/** Counts how long `wait` takes to give a connection. */
export async function waited<T>(database: string, wait: () => Promise<T>): Promise<T> {
  return await waits.time(wait, new HashMap([["database", database]]));
}
