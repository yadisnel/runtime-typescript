import { eq } from "drizzle-orm";
import { drizzle } from "drizzle-orm/node-postgres";
import { integer, pgTable, text } from "drizzle-orm/pg-core";

const users = pgTable("users", { id: integer().primaryKey(), name: text().notNull() });
const db = drizzle("postgres://localhost/app");

export async function user(id: number) {
  return await db.select().from(users).where(eq(users.id, id));
}
