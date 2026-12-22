# Contract: `rt:sqlite`

Exports of `rt:sqlite`.

### `sqlite.open`

```ts
function open(path: string, options?: { readOnly?: boolean; create?: boolean; busyTimeout?: Duration; pragmas?: HashMap<string, string> }): Database;
```

SQLite bundled (D-026): one connection per core in WAL mode, calls on the blocking pool, `busy_timeout` default 5 s; writes serialize through SQLite's lock; `":memory:"` gives a database per core.

### `sqlite.backup`

```ts
function backup(db: Database, toPath: string): Promise<void>;
```

Online backup API.
