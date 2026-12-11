# Contract: `rt:mysql`

Exports of `rt:mysql`.

### `mysql.connect`

```ts
function connect(url: string, options?: MySqlOptions): Database;
```

A per-core pool for MySQL 8.0+ and MariaDB 10.6+: client/server protocol in Rust without I/O, `caching_sha2_password` and `mysql_native_password`, TLS, prepared statements, binary result rows.
