import { i32 } from "rt:num";

import { db } from "./database.ts";

/** How many rows the table has. */
const ROWS: i32 = 10_000;
const MOST: i32 = 500;

interface World {
  readonly id: i32;
  readonly randomNumber: i32;
}

/** A number from 1 to the count of the rows. */
export function chance(): i32 {
  return i32(Math.floor(Math.random() * ROWS)) + 1;
}

/** How many rows a request asks for: 1 when it does not say it well, and 500 at most. */
export function countOf(asked: string | null): i32 {
  const count = asked !== null && /^[0-9]{1,9}$/.test(asked) ? Number(asked) : 1;
  return i32(Math.min(Math.max(count, 1), MOST));
}

export async function world(): Promise<World> {
  return await db().sql<World>`select id, randomnumber as "randomNumber" from world where id = ${chance()}`.one();
}

/** As many rows as `count`, each with a query of its own, as the rules of the benchmark ask. */
export async function worlds(count: i32): Promise<World[]> {
  return await Promise.all(Array.from({ length: count }, world));
}

/** Writes the numbers of `rows`, in the order of their ids so that two requests never wait for each other. */
export async function save(rows: readonly World[]): Promise<void> {
  const sorted = rows.toSorted((a, b) => a.id - b.id);
  await db().transaction(async (tx) => {
    let written = 0;
    for (const { id, randomNumber } of sorted) {
      const { rowsAffected } = await tx.sql`update world set randomnumber = ${randomNumber} where id = ${id}`.exec();
      written += Number(rowsAffected);
    }
    return written;
  });
}
