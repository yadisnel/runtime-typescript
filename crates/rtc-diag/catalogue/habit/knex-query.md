+++
severity = "error"
summary = "A client of Knex is created."
help = "Write the query with `sql` of `rt:sql` and give it the type of its rows."
+++

rt queries a database with SQL. The values of the template are parameters of the query, never part of its text. `sql.id` writes the name of a column and `sql.join` puts together the parts of a query that is built while the program runs.

```ts wrong
import knex from "knex";
export const db = knex({ client: "pg" });
```

```ts right
import { sql } from "rt:sql";
export async function adults(age: number): Promise<{ name: string }[]> {
  return await sql<{ name: string }>`select name from users where age >= ${age}`;
}
```
