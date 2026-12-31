# Contract: `rt:mysql`

Exports of `rt:mysql`.

### `mysql.connect`

```ts
function connect(url: string, options?: MySqlOptions): Database;
```

A per-core pool for MySQL 8.0+ and MariaDB 10.6+: client/server protocol in Rust without I/O, `caching_sha2_password` and `mysql_native_password`, TLS, prepared statements, binary result rows.

```ts
interface MySqlOptions {
  min?: i32; max?: i32; idleTimeout?: Duration; connectTimeout?: Duration; tls?: boolean | TlsClientOptions;
}
```

The options and the address are those of `postgres.connect`, with `mysql://` or `mariadb://`, the port 3306 and `ssl-mode` with the names of the client of MySQL. Another parameter in the address is `ERR_SQL_DATABASE`.

`max`, `min`, `idleTimeout` and `connectTimeout` are those of `rt:postgres` when they are not given. A free connection closes when nobody has used it for `idleTimeout`, except the `min` that were used last. When the
server closes a free connection, as it does when it starts again, the next query opens another in its place.

With `caching_sha2_password`, a server that does not have the password in its cache asks for it as it is. It goes only under TLS: without TLS the server gives an RSA key that nothing ties to it, so the connection fails. `LOAD DATA LOCAL` is refused, because with it a server can read files of the client. The connection has its clock in UTC, and `rowsAffected` counts the rows that an `UPDATE` found, as in PostgreSQL. Each connection keeps 256 statements ready.

A date that the calendar does not have, such as `0000-00-00`, and a `time` below zero or from 24 hours on are `ERR_SQL_DECODE` unless the field is a `string`.
