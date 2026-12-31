// The queries of `rt:sql`: nothing runs until somebody waits for them.

import { Bytes, bytesOver, partOfAny } from "../bytes/bytes.ts";
import type { Call } from "../lang/calls.ts";
import { answered, END, NEXT, QUERY, sqlCall, START } from "./calls.ts";
import type { Database } from "./database.ts";
import { SqlError } from "./errors.ts";
import type { Rendered, SqlFragment } from "./fragment.ts";
import { fieldsOf, packed, Rows } from "./packed.ts";
import { inTurn, type Runner, runnerOf, type Session, withConnection } from "./runner.ts";
import { observed } from "./telemetry.ts";
import type { Transaction } from "./transaction.ts";

const AFFECTED: i64 = 0;
const HAS_ID: i64 = 1;
const LAST_ID: i64 = 2;
const COUNT: i64 = 3;
const LENGTH: i64 = 4;

/** What `exec` gives. */
interface Done {
  rowsAffected: i64;
  lastInsertId?: i64;
}

/** Whether an answer has rows. */
export function hasRows(call: Call): boolean {
  return call.numberAt(COUNT) !== 0;
}

/** The rows of the answer `call`, which ends here. */
export function rowsIn<Row>(call: Call): Row[] {
  const [count, length] = [call.numberAt(COUNT), call.numberAt(LENGTH)];
  const bytes = length === 0
    ? Bytes.empty()
    : bytesOver({ bytes: call.bytesAt(0), start: 0, length });
  call.end();
  const fields = fieldsOf<Row>();
  const rows: Row[] = [];
  if (fields.kinds.length === 0 || length === 0) {
    return rows;
  }
  const reader = new Rows<Row>(fields, bytes);
  for (let at: i64 = 0; at < count; at += 1) {
    rows.push(reader.next());
  }
  return rows;
}

function questionOf(operation: i64, connection: i64, asked: Rendered, fields: string): Call {
  const call = sqlCall(operation).number(connection).text(asked.text).text(fields);
  return call.bytes(partOfAny(packed(asked.values)));
}

/** The rows of the cursor `cursor`, which ends with them or before. */
async function* rowsOf<Row>(session: Session, cursor: i64, fields: string): AsyncGenerator<
  Row,
  void,
  void
> {
  const next = async (): Promise<Call> =>
    await answered(sqlCall(NEXT).number(session.connection).number(cursor).text(fields));
  try {
    while (true) {
      const call = await inTurn(session, next);
      const isLast = !hasRows(call);
      yield* rowsIn<Row>(call);
      if (isLast) {
        return;
      }
    }
  } finally {
    await inTurn(session, async () => {
      (await answered(sqlCall(END).number(session.connection).number(cursor))).end();
    });
  }
}

/**
 * A query that runs when you ask for its rows.
 * @example
 * ```ts
 * async function names(): Promise<string[]> {
 *   const found: string[] = [];
 *   for await (const row of sql<{ name: string }>`select name from users`.stream()) {
 *     found.push(row.name);
 *   }
 *   return found;
 * }
 * ```
 */
export class SqlQuery<Row> {
  readonly #fragment: SqlFragment;
  readonly #runner: () => Runner;

  /** `runner` is asked for when the query runs. */
  constructor(fragment: SqlFragment, runner: () => Runner) {
    this.#fragment = fragment;
    this.#runner = runner;
  }

  /** What `query` runs, and where. */
  static partsIn<Row>(query: SqlQuery<Row>): { fragment: SqlFragment; runner: Runner } {
    return { fragment: query.#fragment, runner: query.#runner() };
  }

  then<R, E = never>(ok: (rows: Row[]) => R, failed?: (error: unknown) => E): Promise<R | E> {
    return this.#rows().then(ok, failed);
  }

  /** The only row. */
  async one(): Promise<Row> {
    const row = await this.maybeOne();
    if (row === undefined) {
      throw new SqlError("the query gave no row", "ERR_SQL_NO_ROWS");
    }
    return row;
  }

  /** The only row, or nothing. */
  async maybeOne(): Promise<Row | undefined> {
    const rows = await this.#rows();
    if (rows.length > 1) {
      throw new SqlError(`the query gave ${rows.length} rows`, "ERR_SQL_TOO_MANY_ROWS");
    }
    return rows[0];
  }

  /** Runs the query without its rows. */
  async exec(): Promise<Done> {
    const call = await this.#run("");
    const [rowsAffected, hasId, id] = [
      call.numberAt(AFFECTED),
      call.numberAt(HAS_ID),
      call.numberAt(LAST_ID),
    ];
    call.end();
    return hasId === 0 ? { rowsAffected } : { rowsAffected, lastInsertId: id };
  }

  /** The rows little by little. The connection is for them until the loop ends. */
  async *stream(): AsyncGenerator<Row, void, void> {
    const runner = this.#runner();
    const asked = this.#fragment.render(runner.dialect);
    const { text } = fieldsOf<Row>();
    const session = await runner.session();
    try {
      const cursor = await inTurn(session, async () => {
        const call = await observed(runner.dialect, runner.database, asked.text, () =>
          answered(questionOf(START, session.connection, asked, text)));
        const id = call.numberAt(0);
        call.end();
        return id;
      });
      yield* rowsOf<Row>(session, cursor, text);
    } finally {
      session.end();
    }
  }

  /** The same query in another database or inside a transaction. */
  on(db: Database | Transaction): SqlQuery<Row> {
    return new SqlQuery<Row>(this.#fragment, () => runnerOf(db));
  }

  async #rows(): Promise<Row[]> {
    return rowsIn<Row>(await this.#run(fieldsOf<Row>().text));
  }

  async #run(fields: string): Promise<Call> {
    const runner = this.#runner();
    const asked = this.#fragment.render(runner.dialect);
    return await withConnection(runner, (connection) =>
      observed(runner.dialect, runner.database, asked.text, () =>
        answered(questionOf(QUERY, connection, asked, fields))));
  }
}
