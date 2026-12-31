import { useDatabase } from "rt:sql";
import { sqlite } from "rt:sqlite";

export const db = sqlite.open("library.db");
useDatabase(db);
