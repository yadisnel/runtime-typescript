+++
severity = "error"
summary = "A client of Prisma is created."
help = "Write the query with `sql` of `rt:sql` and give it the type of its rows."
+++

rt queries a database with SQL. The values of the template are parameters of the query, never part of its text. The type argument says what each row has.

```ts wrong
import { PrismaClient } from "@prisma/client";
export const prisma = new PrismaClient();
```

```ts right
import { sql } from "rt:sql";
export async function users(): Promise<{ id: number }[]> {
  return await sql<{ id: number }>`select id from users`;
}
```
