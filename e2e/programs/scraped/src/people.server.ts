// A server function that asks a database, whose answer the core keeps.
import { cached } from "rt:cache";
import { query } from "rt:http";
import { sqlite } from "rt:sqlite";

const db = sqlite.open(":memory:");

const count = cached(async (): Promise<number> => {
  const rows = await db.sql<{ people: number }>`select 3 as people`;
  return rows[0]?.people ?? 0;
});

export const people = query(async () => await count());
