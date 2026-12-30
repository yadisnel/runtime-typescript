---
name: rt-add-migration
description: Change the tables of the database of an rt project with a migration that its queries are checked against. Use it when the task asks for a new table, a new column or an index.
---

The files of `migrations/` make the database, in the order of their numbers. `rt sql prepare` runs them in a database of its
own. The types of each query go in `.rt/sql/`, where `rt check` reads them.

1. Create the two files of the migration. One makes the change and the other undoes it.

   ```sh
   rt sql new notes
   ```

2. Write the change. Each migration runs in a transaction.

   ```sql migrations/0001_notes.sql
   create table notes (
     id integer primary key,
     text text not null,
     archived integer not null default 0
   ) strict;
   ```

3. Write how to undo it.

   ```sql migrations/0001_notes.down.sql
   drop table notes;
   ```

4. Write the queries with the template `sql`. What goes in `${}` is a parameter, so no value changes the query.

   ```ts src/notes.ts
   import type { Database } from "rt:sql";

   interface Note {
     readonly id: i64;
     readonly text: string;
   }

   export async function active(db: Database): Promise<Note[]> {
     return await db.sql<Note>`select id, text from notes where archived = 0 order by id`;
   }

   export async function add(db: Database, text: string): Promise<void> {
     await db.sql`insert into notes (text) values (${text})`;
   }
   ```

5. Test them with a database in memory.

   ```ts tests/notes.test.ts
   import { migrate } from "rt:sql";
   import { sqlite } from "rt:sqlite";
   import { expect, test } from "rt:test";

   import { active, add } from "../src/notes.ts";

   test("a note is added", async () => {
     const db = sqlite.open(":memory:");
     await migrate({ database: db });
     await add(db, "Buy tea");
     expect((await active(db)).map((note) => note.text)).toEqual(["Buy tea"]);
     await db.close();
   });
   ```

6. Check the queries against the new tables. When `rt.toml` has `[database] url`, leave out `--database`.
   Then run `rt test`.

   ```sh
   rt sql prepare --database sqlite:app.db
   rt check
   rt lint --deny-warnings
   rt fmt --check src tests
   ```

## Conventions

- Never change a migration that has run somewhere: `migrate` refuses a file that is not the one that it applied. Add another.
- Put the files of `.rt/sql/` in the repository. `rt sql prepare --check` says in CI whether they are old.
- With `migrate = true` in `[database]`, the program applies the migrations that are left before it takes requests.
- `rt sql diff <name>` writes the migration for you from a `schema.sql` that has the tables as you want them.
