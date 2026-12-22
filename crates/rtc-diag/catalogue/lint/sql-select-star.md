+++
severity = "warning"
summary = "A typed query asks for `select *`."
help = "Write the names of the columns the query reads."
+++

The type of the row says which columns your code expects. With `select *` the database gives whatever the table has that day: a new column travels for nothing. The query fails when it runs if one was renamed.

```ts wrong
import { db } from "rt:sql";
export const users = await db.sql<{ id: number }>`select * from users`;
```

```ts right
import { db } from "rt:sql";
export const users = await db.sql<{ id: number }>`select id from users`;
```
