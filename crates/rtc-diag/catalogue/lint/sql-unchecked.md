+++
severity = "warning"
summary = "A query has a part that is known only when the program runs."
help = "Write a whole query for each case, or a `sql.fragment` in a `const`."
+++

`rt sql prepare` asks the database about the text of each query. When a part of the text is chosen while the program runs, nobody checks its columns nor its types until the first request. A value is a parameter and does not change the text.

```ts wrong
import { sql } from "rt:sql";
export async function names(column: string): Promise<{ name: string }[]> {
  return await sql<{ name: string }>`select name from users order by ${sql.id(column)}`;
}
```

```ts right
import { sql } from "rt:sql";
export async function names(byAge: boolean): Promise<{ name: string }[]> {
  if (byAge) {
    return await sql<{ name: string }>`select name from users order by age`;
  }
  return await sql<{ name: string }>`select name from users order by name`;
}
```
