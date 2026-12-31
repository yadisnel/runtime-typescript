// The transactions of `rt:sql` and the pool of a core, on SQLite.
import { type SqlQuery, SqlError, type Transaction } from "rt:sql";
import { sqlite } from "rt:sqlite";

const lines: string[] = [];
const db = sqlite.open(":memory:");

interface Counted {
  count: i64;
}

async function count(): Promise<i64> {
  const { count } = await db.sql<Counted>`select count(*) as count from t`.one();
  return count;
}

function insert(tx: Transaction, value: string): SqlQuery<void> {
  return tx.sql`insert into t (value) values (${value})`;
}

async function failure(action: () => Promise<unknown>): Promise<string> {
  try {
    await action();
    return "no error";
  } catch (error) {
    return error instanceof SqlError ? error.code : String(error);
  }
}

export async function run(): Promise<string> {
  await db.sql`create table t (value text unique)`;
  const result = await db.transaction(async (tx) => {
    await insert(tx, "a");
    await insert(tx, "b");
    return "done";
  });
  lines.push(`commit: ${result} ${await count()}`);

  const undone = await failure(() =>
    db.transaction(async (tx) => {
      await insert(tx, "c");
      throw new Error("no");
    })
  );
  lines.push(`rollback: ${undone} ${await count()}`);

  await db.transaction(async (tx) => {
    await insert(tx, "d");
    const inner = await failure(() =>
      tx.savepoint(async (nested) => {
        await insert(nested, "e");
        await insert(nested, "a");
      })
    );
    lines.push(`savepoint: ${inner}`);
    await tx.savepoint((nested) => insert(nested, "f").exec());
  });
  lines.push(`after savepoints: ${await count()}`);

  // The end of the transaction takes its savepoints away, as a deadlock does in MySQL. The first error is the one to see.
  const ended = await failure(() =>
    db.transaction((tx) =>
      tx.savepoint(async (nested) => {
        await nested.sql`rollback`;
        throw new Error("first");
      })
    )
  );
  lines.push(`ended: ${ended}`);

  // The queries of a transaction that start together go one after another, and those of others wait for its end.
  const together = db.transaction(async (tx) => {
    await Promise.all(["g", "h", "i"].map((value) => insert(tx, value).exec()));
    for await (const { value } of tx.sql<{ value: string }>`select value from t order by value`.stream()) {
      await tx.sql`update t set value = ${value + "!"} where value = ${value}`;
      break;
    }
  });
  const [, outside] = await Promise.all([together, count()]);
  lines.push(`together: ${outside}`);

  let kept: Transaction | undefined;
  await db.transaction(async (tx) => {
    kept = tx;
  });
  const late = kept;
  if (late !== undefined) {
    lines.push(`late: ${await failure(() => insert(late, "z").exec())}`);
  }

  const reading = await failure(() =>
    db.transaction((tx) => tx.sql<Counted>`select count(*) as count from t`.one(), { readOnly: true })
  );
  const { open, idle, waiting } = db.stats();
  lines.push(`read only: ${reading} ${open} ${idle} ${waiting}`);
  await db.close();
  return lines.join("\n");
}
