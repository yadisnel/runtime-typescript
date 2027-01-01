// Two transactions that wait for each other, and a program that does not look at the error of the one that loses.
import type { Database, Transaction } from "rt:sql";

interface Found {
  id: i32;
  n: i32;
}

async function add(tx: Transaction, id: number): Promise<void> {
  await tx.sql`update locked set n = n + 1 where id = ${id}`;
}

async function unseen(action: Promise<void>): Promise<void> {
  try {
    await action;
  } catch {
    // The end of the transaction says it.
  }
}

/** Each transaction adds one to the three rows, and the one that the server undid does it again. */
export async function deadlock(db: Database): Promise<string[]> {
  await db.sql`drop table if exists locked`;
  await db.sql`create table locked (id int primary key, n int not null)`;
  await db.sql`insert into locked (id, n) values (1, 0), (2, 0), (3, 0)`;
  let attempts = 0;
  const both = Promise.withResolvers<void>();
  const change = async (first: number, second: number): Promise<void> => {
    await db.transaction(async (tx) => {
      await add(tx, first);
      attempts += 1;
      if (attempts === 2) {
        both.resolve();
      }
      await both.promise;
      await unseen(add(tx, second));
      await unseen(add(tx, 3));
    });
  };
  await Promise.all([change(1, 2), change(2, 1)]);
  const rows = await db.sql<Found>`select id, n from locked order by id`;
  await db.sql`drop table locked`;
  return [`${attempts} attempts`, rows.map(({ n }) => n).join(" ")];
}
