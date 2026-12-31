# Contract: `rt:postgres`

Exports of `rt:postgres`.

### `postgres.connect`

```ts
function connect(url: string, options?: PgOptions): Database;
```

A per-core pool for a PostgreSQL 13+ server: wire protocol 3.0 written in Rust without I/O, SCRAM-SHA-256 and TLS, extended query protocol with a prepared statement cache per connection, pipelining, binary format for numeric, date and array types.

```ts
interface PgOptions {
  min?: i32; max?: i32; idleTimeout?: Duration; connectTimeout?: Duration;
  statementTimeout?: Duration; applicationName?: string; tls?: boolean | TlsClientOptions;
}
```

`max` is 10 per core, `min` is 0, `idleTimeout` is five minutes and `connectTimeout` is ten seconds when they are not given. `statementTimeout` is the `statement_timeout` of the session, and there is none by default.

A free connection closes when nobody has used it for `idleTimeout`, except the `min` that were used last. When the
server closes a free connection, as it does when it starts again, the next query opens another in its place.

The address is `postgres://user:password@host:port/database?name=value`, with `%` sequences for the characters that would end a part. The port is 5432 and the host `localhost` when it has none, and it always has a user. `sslmode` and `connect_timeout` have the names of libpq, and any other parameter goes to the server as one of the session, such as `search_path`. An option wins over the address. An address that cannot be read is `ERR_SQL_DATABASE`, whose text never has the password.

Without `tls` nor `sslmode`, a connection has TLS when the server has it. `tls: true`, the options of `tls.connect`, and the modes from `require` on refuse a server without it, and `tls: false` and `disable` never ask for it. The certificate is checked in every mode that uses TLS, also in `require` and `prefer`, where libpq does not check it.

A password goes with SCRAM-SHA-256, tied to the certificate of the server when it has `SCRAM-SHA-256-PLUS`. A server that asks for it as it is gets it only under TLS, and one that asks for MD5 is refused. Each connection keeps 256 statements ready and closes the one that was used the longest time ago. A statement that the server forgot, or that a migration changed, is prepared again once when the query did not run and no transaction is open. An `infinity` of `date` or `timestamptz` is of no `PlainDate` or `Timestamp`, so it is `ERR_SQL_DECODE` unless the field is a `string`.

### `postgres.listen`

```ts
function listen(channel: string, options?: { database?: Database }): AsyncIterable<{ channel: string; payload: string }>;
```

`LISTEN` on a connection of its own for each loop, which is of no pool and closes when the loop ends. The database is that of `sql` when there is no `database`. An error of the first connection ends the loop. When the connection breaks later, it opens and listens again after 0.1 seconds, and each attempt waits twice as long as the one before, up to ten seconds; the server keeps nothing for a client that is not there, so the notifications of that time are lost. An error that is not `ERR_SQL_CONNECTION`, such as that of a closed database, ends the loop.

### `postgres.notify`

```ts
function notify(channel: string, payload: string): Promise<void>;
```

`pg_notify` in the database of `sql`. Those who listen get the notification at once, because the call is a transaction of its own.

### `postgres.copyFrom`

```ts
function copyFrom(table: string, columns: string[], rows: AsyncIterable<SqlValue[]> | Iterable<SqlValue[]>): Promise<i64>;
```

`COPY … FROM STDIN` in binary format in the database of `sql`, and the number of rows. `table` may have the name of its schema and a dot before. The names are those of `sql.id`. A row that does not have one value for each column, a value that is not of the type of its column (`ERR_SQL_PARAMETER`) and an error of `rows` take back all the rows. A `COPY` has its connection for itself until it ends.

### `postgres.copyTo`

```ts
function copyTo<Row>(query: SqlQuery<Row>): AsyncIterable<Row>;
```

`COPY (query) TO STDOUT` in the database or the transaction of the query, whose rows come as the loop asks for them. A query with parameters is `ERR_SQL_PARAMETER`, because `COPY` has none. A loop that ends before the rows do closes the connection, except in a transaction, where the rest of the rows go nowhere.
