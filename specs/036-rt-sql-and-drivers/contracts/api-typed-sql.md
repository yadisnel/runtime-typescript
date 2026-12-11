# Contract: checked SQL

Commands and build behaviour.

### `rt sql prepare`

```ts
rt sql prepare [--database <url>] [--check]
```

Connects to the development database, runs `migrations/` on a scratch schema, prepares every `sql` template of the project without executing it, and writes `.rt/sql/<hash>.json` with the parameter and column types; `--check` fails when the records are out of date (for CI).

### `checked queries`

```ts
sql<Row>`…` checked at build
```

With records present, the build checks each query: unknown tables or columns (`sql::unknown-column`), parameter types that do not map to the column types (`sql::param-type`), a `Row` type whose fields do not match the result columns and their nullability (`sql::row-mismatch`).

### `inferred rows`

```ts
sql`select id, name from users`
```

Without an explicit `Row`, the row type is inferred from the record: `{ id: i64; name: string }`, with `| null` for nullable columns.

### `rt sql schema`

```ts
rt sql schema [--out src/db/schema.ts]
```

Generates TypeScript types of the tables (one row type per table) from the migrated schema.

### `rt sql diff`

```ts
rt sql diff <name>
```

Compares the migrated schema with a target schema file (`schema.sql`) and writes a new migration with the statements that move from one to the other, for review.

### `rt sql new`

```ts
rt sql new <name>
```

Creates `migrations/NNNN_<name>.sql` and its `.down.sql`.
