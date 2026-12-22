# Contract: `rt:postgres`

Exports of `rt:postgres`.

### `postgres.connect`

```ts
function connect(url: string, options?: PgOptions): Database;
```

A per-core pool for a PostgreSQL 13+ server: wire protocol 3.0 written in Rust without I/O (D-026), SCRAM-SHA-256 and TLS, extended query protocol with a prepared statement cache per connection, pipelining, binary format for numeric, date and array types. Options: `min`, `max` (default 10 per core), `idleTimeout`, `statementTimeout`, `applicationName`, `tls`.

A password goes with SCRAM-SHA-256, tied to the certificate of the server when it has `SCRAM-SHA-256-PLUS`. A server that asks for it as it is gets it only under TLS, and one that asks for MD5 is refused. Each connection keeps 256 statements ready and closes the one that was used the longest time ago. A statement that the server forgot, or that a migration changed, is prepared again once when the query did not run and no transaction is open. An `infinity` of `date` or `timestamptz` is of no `PlainDate` or `Timestamp`, so it is `ERR_SQL_DECODE` unless the field is a `string`.

### `postgres.listen`

```ts
function listen(channel: string, options?: { database?: Database }): AsyncIterable<{ channel: string; payload: string }>;
```

`LISTEN` on a dedicated connection of the core; reconnects and re-listens.

### `postgres.notify`

```ts
function notify(channel: string, payload: string): Promise<void>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `postgres.copyFrom`

```ts
function copyFrom(table: string, columns: string[], rows: AsyncIterable<SqlValue[]> | Iterable<SqlValue[]>): Promise<i64>;
```

`COPY … FROM STDIN` in binary format. A `COPY` has its connection for itself until it ends.

### `postgres.copyTo`

```ts
function copyTo<Row>(query: SqlQuery<Row>): AsyncIterable<Row>;
```

`COPY (query) TO STDOUT`.
