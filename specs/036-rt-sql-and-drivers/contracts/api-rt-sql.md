# Contract: `rt:sql`

Exports of `rt:sql`.

### `sql`

```ts
function sql<Row = void>(strings: TemplateStringsArray, ...values: SqlValue[]): SqlQuery<Row>;
```

A parameterized query on the default database of the project (`[database]` of `rt.toml`): every interpolation is a bound parameter, never text; awaiting it returns `Row[]`, each row decoded and validated against `Row` by column name (section 6.3). Building SQL text any other way does not compile (`sql::concatenation`).

### `SqlQuery.prototype.then`

```ts
then<R>(ok: (rows: Row[]) => R): Promise<R>;
```

Awaiting runs the query.

### `SqlQuery.prototype.one`

```ts
one(): Promise<Row>;
```

One row; `ERR_SQL_NO_ROWS` or `ERR_SQL_TOO_MANY_ROWS`.

### `SqlQuery.prototype.maybeOne`

```ts
maybeOne(): Promise<Row | undefined>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `SqlQuery.prototype.exec`

```ts
exec(): Promise<{ rowsAffected: i64; lastInsertId?: i64 }>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `SqlQuery.prototype.stream`

```ts
stream(): AsyncIterable<Row>;
```

Server-side cursor or row-by-row streaming; constant memory.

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

Behaviour as described; errors carry the stable codes of this specification.

### `sql.fragment`

```ts
function fragment(strings: TemplateStringsArray, ...values: SqlValue[]): SqlFragment;
```

A composable piece with its own parameters.

### `sql.values`

```ts
function values<T extends object>(rows: T[], columns: (keyof T & string)[]): SqlFragment;
```

Multi-row `VALUES` list with parameters.

### `sql.in`

```ts
function in_<T extends SqlValue>(values: T[]): SqlFragment;
```

Exported as `sql.in`; a parameter list, or an array parameter on PostgreSQL.

### `transaction`

```ts
function transaction<T>(f: (tx: Transaction) => Promise<T>, options?: { isolation?: "read committed" | "repeatable read" | "serializable"; readOnly?: boolean; retries?: i32 }): Promise<T>;
```

Commits when `f` resolves, rolls back when it throws; retries on serialization failures (`40001`) and deadlocks (`40P01`) up to `retries` (default 3).

### `Transaction.prototype.sql`

```ts
sql<Row = void>(strings: TemplateStringsArray, ...values: SqlValue[]): SqlQuery<Row>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Transaction.prototype.savepoint`

```ts
savepoint<T>(f: (tx: Transaction) => Promise<T>): Promise<T>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `database`

```ts
function database(name?: string): Database;
```

A named database of `[database.<name>]`.

### `Database.prototype.sql`

```ts
sql<Row = void>(strings: TemplateStringsArray, ...values: SqlValue[]): SqlQuery<Row>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Database.prototype.transaction`

```ts
transaction<T>(f: (tx: Transaction) => Promise<T>, options?: TransactionOptions): Promise<T>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Database.prototype.close`

```ts
close(): Promise<void>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Database.prototype.stats`

```ts
stats(): PoolStats;
```

This core's pool: open, idle, waiting, acquired total.

### `migrate`

```ts
function migrate(options?: { dir?: string; database?: string; target?: string; dryRun?: boolean }): Promise<MigrationReport>;
```

Applies `migrations/NNNN_name.sql` files in order inside transactions, recording each in `rt_migrations` with its checksum; a changed applied file fails with `ERR_MIGRATION_CHANGED`; down migrations from `NNNN_name.down.sql` with `target`. Runs only on core 0 and under a database advisory lock.

### `migrationStatus`

```ts
function migrationStatus(options?: { dir?: string; database?: string }): Promise<MigrationInfo[]>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `SqlError`

```ts
class SqlError extends Error { code: string; sqlState?: string; constraint?: string; detail?: string; position?: i32 }
```

`code` is `ERR_SQL_*`; `sqlState` is the database's code (`23505` unique violation).

### `SqlValue`

```ts
type SqlValue = null | boolean | i32 | i64 | f64 | string | decimal | bigint | Bytes | Uint8Array | Date | Timestamp | PlainDate | PlainTime | PlainDateTime | JsonValue | SqlValue[] | SqlFragment;
```

Type mapping in `contracts/type-mapping.md`.
