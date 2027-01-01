# Contract: `rt:sql`

Exports of `rt:sql`.

### `sql`

```ts
function sql<Row = void>(strings: TemplateStringsArray, ...values: SqlValue[]): SqlQuery<Row>;
```

A parameterized query on the default database of the project (`[database]` of `rt.toml`): every interpolation is a bound parameter, never text; awaiting it returns `Row[]`, each row decoded and validated against `Row` by column name. Building SQL text any other way does not compile (`sql::concatenation`).

The rule covers `sql`, `sql.fragment`, the `sql` of a database and of a transaction, and each function of the program that
takes the texts of a template and returns an `SqlQuery` or an `SqlFragment`. They are written before a template literal: a
call with parentheses, `call`, `apply` and `bind`, and the tag as a value are errors.

A parameter between quotes is `sql::quoted-parameter`. The quotes are `'`, `"`, the backquote and the `$$` or `$name$` of
PostgreSQL; those in a comment are none. A `\` escapes only in a text that starts with `e'`, as in standard SQL.

### `SqlQuery.prototype.then`

```ts
then<R, E = never>(ok: (rows: Row[]) => R, failed?: (error: unknown) => E): Promise<R | E>;
```

Awaiting runs the query, once each time. A query without a row type gives no rows.

### `SqlQuery.prototype.one`

```ts
one(): Promise<Row>;
```

One row; `ERR_SQL_NO_ROWS` or `ERR_SQL_TOO_MANY_ROWS`.

### `SqlQuery.prototype.maybeOne`

```ts
maybeOne(): Promise<Row | undefined>;
```

The row, or `undefined` when there is none; `ERR_SQL_TOO_MANY_ROWS` for several.

### `SqlQuery.prototype.exec`

```ts
exec(): Promise<{ rowsAffected: i64; lastInsertId?: i64 }>;
```

Runs the query without its rows. `lastInsertId` is there after an insertion in MySQL and SQLite; PostgreSQL gives the identifiers with `returning`.

### `SqlQuery.prototype.stream`

```ts
stream(): AsyncIterable<Row>;
```

Server-side cursor or row-by-row streaming; constant memory. The loop keeps its connection until it ends; the other queries of a transaction can run between two rows.

### `SqlQuery.prototype.on`

```ts
on(db: Database | Transaction): SqlQuery<Row>;
```

Runs on another database or inside a transaction.

### `sql.id`

```ts
function id(name: string): SqlFragment;
```

A quoted identifier (table or column name) validated against `[A-Za-z_][A-Za-z0-9_$]*`, for names chosen at run time.

### `sql.join`

```ts
function join(parts: SqlFragment[], separator: SqlFragment): SqlFragment;
```

The pieces with `separator` between them.

### `sql.fragment`

```ts
function fragment(strings: TemplateStringsArray, ...values: SqlValue[]): SqlFragment;
```

A composable piece with its own parameters.

### `sql.values`

```ts
function values<T extends object>(rows: T[], columns: (keyof T & string)[]): SqlFragment;
```

`values (…), (…)` with a parameter for each of `columns` of each row. `ERR_SQL_PARAMETER` without rows or columns, and for a property that is not a `SqlValue`.

### `sql.in`

```ts
function in_<T extends SqlValue>(values: T[]): SqlFragment;
```

Exported as `sql.in`; a parameter for each value, between brackets: `where id in ${sql.in(ids)}`. An empty list matches nothing.

### `transaction`

```ts
function transaction<T>(f: (tx: Transaction) => Promise<T>, options?: { isolation?: "read committed" | "repeatable read" | "serializable"; readOnly?: boolean; retries?: i32 }): Promise<T>;
```

Commits when `f` resolves, rolls back when it throws; retries on serialization failures (`40001`) and deadlocks (`40P01`) up to `retries` (default 3). When an error of a query undid the transaction in the server and `f` resolves all the same, the promise rejects with that error, and it is tried again as if `f` had thrown it: any error does so in PostgreSQL, and a deadlock in MySQL, where no later query of the transaction runs.

### `Transaction.prototype.sql`

```ts
sql<Row = void>(strings: TemplateStringsArray, ...values: SqlValue[]): SqlQuery<Row>;
```

A query of the transaction. Those that start together go one after another; `ERR_SQL_CLOSED` once the transaction ended.

### `Transaction.prototype.savepoint`

```ts
savepoint<T>(f: (tx: Transaction) => Promise<T>): Promise<T>;
```

Runs `f` after a savepoint. When it throws, what it did is undone and the transaction goes on.

### `database`

```ts
function database(name?: string): Database;
```

A named database of `[database.<name>]`, or that of `[database]` without a name; `ERR_SQL_DATABASE` when `rt.toml` does not have it.

### `useDatabase`

```ts
function useDatabase(db: Database, name?: string): void;
```

Makes a database that the program opened the one of `sql` and `transaction`, or with a name the one that `database(name)` gives. Those of `rt.toml` have their places when the program starts.

### `Database.prototype.sql`

```ts
sql<Row = void>(strings: TemplateStringsArray, ...values: SqlValue[]): SqlQuery<Row>;
```

A query of this database.

### `Database.prototype.transaction`

```ts
transaction<T>(f: (tx: Transaction) => Promise<T>, options?: TransactionOptions): Promise<T>;
```

As `transaction`, in this database.

### `Database.prototype.close`

```ts
close(): Promise<void>;
```

Closes the free connections; those in use close when they come back. Who waits for one, and who asks later, gets `ERR_SQL_CLOSED`.

### `Database.prototype.stats`

```ts
stats(): PoolStats;
```

This core's pool: open, idle, waiting, acquired total.

### `migrate`

```ts
function migrate(options?: { dir?: string; database?: string | Database; target?: string; dryRun?: boolean }): Promise<MigrationReport>;
```

Applies `migrations/NNNN_name.sql` files in order inside transactions, recording each in `rt_migrations` with its checksum; a changed applied file fails with `ERR_MIGRATION_CHANGED`; down migrations from `NNNN_name.down.sql` with `target`. The report has the names of those that ran and were undone: `{ applied: string[]; undone: string[] }`. `target` is the number of a migration, and `0` undoes all; `dryRun` only says what would run. `ERR_MIGRATION` when the files have no order, when the file of an applied one is missing, and when one to undo has no `.down.sql`. Runs only on core 0 and under a database advisory lock.

### `migrationStatus`

```ts
function migrationStatus(options?: { dir?: string; database?: string | Database }): Promise<MigrationInfo[]>;
```

The migrations of the folder in their order: `{ name: string; applied: boolean }`.

### `SqlError`

```ts
class SqlError extends Error { code: string; sqlState?: string; constraint?: string; detail?: string; position?: i32 }
```

`code` is `ERR_SQL_*` or `ERR_MIGRATION*`; `sqlState` is the database's code (`23505` unique violation), which is the number of the extended result code in SQLite (`2067`). No message has a value of a query.

### `SqlValue`

```ts
type SqlValue = null | undefined | boolean | i32 | i64 | f64 | string | decimal | bigint | Bytes | Uint8Array | Date | Timestamp | PlainDate | PlainTime | PlainDateTime | JsonValue | SqlValue[] | SqlFragment;
```

Type mapping in `contracts/type-mapping.md`.
