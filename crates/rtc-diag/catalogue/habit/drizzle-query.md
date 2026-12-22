+++
severity = "error"
summary = "A function of Drizzle is called."
help = "Write the query with `sql` of `rt:sql` and give it the type of its rows."
+++

rt queries a database with SQL. The values of the template are parameters of the query, never part of its text. The type argument says what each row has. The tables are declared in SQL migrations.

```ts wrong
import { drizzle } from "drizzle-orm/node-postgres";
export const db = drizzle("postgres://localhost/app");
```

```ts right
import { sql } from "rt:sql";
export async function users(): Promise<{ id: number }[]> {
  return await sql<{ id: number }>`select id from users`;
}
```
