import { createClient } from "@libsql/client";
import { drizzle } from "drizzle-orm/libsql";

const file = createClient({ url: "file:library.db" });

export const db = drizzle(file);
