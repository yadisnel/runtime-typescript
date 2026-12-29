// The migrations of `rt:sql` on SQLite, in a temporary folder (036 FR-006).
// @std: sql/migrations
import { remove, tempDir, writeText } from "rt:fs";
import { migrate, migrationStatus, SqlError } from "rt:sql";
import { migrationsOf } from "rt:sql/migrations";
import { sqlite } from "rt:sqlite";

const lines: string[] = [];

async function show(name: string, action: () => Promise<string>): Promise<void> {
  try {
    lines.push(`${name}: ${await action()}`);
  } catch (error) {
    lines.push(`${name}: ${error instanceof SqlError ? `${error.code} ${error.message}` : String(error)}`);
  }
}

function named(files: string[]): string {
  try {
    return migrationsOf(files.map((file): [string, string] => [file, ""])).map((one) => one.name).join(" ");
  } catch (error) {
    return error instanceof SqlError ? error.message : String(error);
  }
}

export async function run(): Promise<string> {
  const folder = await tempDir();
  const dir = folder.path;
  const db = sqlite.open(`${dir}/data.db`);
  const move = async (options: { target?: string; dryRun?: boolean }): Promise<string> => {
    const { applied, undone } = await migrate({ database: db, dir, ...options });
    return `+${applied.join(" ")} -${undone.join(" ")}`;
  };
  const status = async (): Promise<string> =>
    (await migrationStatus({ database: db, dir })).map((one) => `${one.name}=${one.applied}`).join(" ");

  await writeText(`${dir}/0001_users.sql`, "create table users (id integer);\ncreate table roles (id integer);");
  await writeText(`${dir}/0001_users.down.sql`, "drop table users; drop table roles;");
  await writeText(`${dir}/0002_names.sql`, "alter table users add column name text;");
  await show("dry run", () => move({ dryRun: true }));
  await show("status", status);
  await show("first", () => move({ target: "1" }));
  await show("status", status);
  await show("all", () => move({}));
  await show("again", () => move({}));
  await show("no way back", () => move({ target: "1" }));
  await writeText(`${dir}/0002_names.down.sql`, "alter table users drop column name;");
  await show("back", () => move({ target: "0" }));
  await show("status", status);
  await show("forward", () => move({}));

  await writeText(`${dir}/0003_bad.sql`, "create table good (id integer); create tabl bad;");
  await show("bad", () => move({}));
  await show("good", async () => {
    const found = await db.sql<{ name: string }>`select name from sqlite_master where name = 'good'`;
    return String(found.length);
  });
  await remove(`${dir}/0003_bad.sql`);
  await show("unknown target", () => move({ target: "9" }));
  await writeText(`${dir}/0002_names.sql`, "alter table users add column other text;");
  await show("changed", () => move({}));
  await remove(`${dir}/0002_names.sql`);
  await remove(`${dir}/0002_names.down.sql`);
  await show("missing", () => move({}));
  await db.close();
  await remove(dir, { recursive: true });

  lines.push(`names: ${named(["0010_b.sql", "0002_a.sql", "README.md"])}`);
  lines.push(`bad name: ${named(["users.sql"])}`);
  lines.push(`same number: ${named(["0001_a.sql", "00001_b.sql"])}`);
  lines.push(`alone: ${named(["0001_a.down.sql"])}`);
  return lines.join("\n");
}
