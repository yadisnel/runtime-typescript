// The migrations that a server runs before it listens (054 FR-002), here with the files of the folder `migrations`.
// @std: sql/migrate
// @exits: 0
import { exit } from "rt:cli";
import { tempDir } from "rt:fs";
import { migrationStatus, useDatabase } from "rt:sql";
import { migrateAtStart } from "rt:sql/migrate";
import { sqlite } from "rt:sqlite";

const NEVER = 0;
const ALWAYS = 1;
const IF_ANY = 2;

async function applied(): Promise<string> {
  return (await migrationStatus()).map((one) => `${one.name}=${one.applied}`).join(" ");
}

export async function run(): Promise<string> {
  await migrateAtStart(IF_ANY);
  try {
    await migrateAtStart(ALWAYS);
  } catch (error) {
    console.log(error instanceof Error ? error.message : "");
  }
  const folder = await tempDir();
  useDatabase(sqlite.open(`${folder.path}/data.db`));
  await migrateAtStart(NEVER);
  console.log(await applied());
  await migrateAtStart(IF_ANY);
  console.log(await applied());
  await migrateAtStart(ALWAYS);
  return exit();
}
