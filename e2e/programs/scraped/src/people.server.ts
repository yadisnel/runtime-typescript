// A server function that asks a database, whose answer the core keeps.
import { cached } from "rt:cache";
import { query } from "rt:http";
import { sqlite } from "rt:sqlite";

const db = sqlite.open(":memory:");

const total = cached(async (): Promise<number> => {
  const rows = await db.sql<{ total: number }>`select 3 as total`;
  return rows[0]?.total ?? 0;
});

export const people = query(async () => await total());
