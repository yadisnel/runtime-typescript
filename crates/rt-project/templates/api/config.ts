// The settings of the application, and the database that they name.
import { config, defineConfig } from "rt:config";
import { useDatabase } from "rt:sql";
import { sqlite } from "rt:sqlite";

interface Settings {
  database: string;
}

const FILE = "{{name}}.db";

defineConfig<Settings>({ database: { default: FILE, description: "The file with the data" } });

useDatabase(sqlite.open(config<Settings>().database));
