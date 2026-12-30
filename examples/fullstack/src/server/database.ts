// The database of the application: a file, whose path is in `DATABASE`.
import { env } from "rt:config";
import { useDatabase } from "rt:sql";
import { sqlite } from "rt:sqlite";

useDatabase(sqlite.open(env.get("DATABASE") ?? "fullstack.db"));
