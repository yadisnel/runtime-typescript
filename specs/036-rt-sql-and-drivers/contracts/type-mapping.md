# Contract: SQL type mapping

| rt type | PostgreSQL | MySQL | SQLite |
| --- | --- | --- | --- |
| `boolean` | `boolean` | `tinyint(1)` | `integer` 0 or 1 |
| `i32` | `integer` | `int` | `integer` |
| `i64` | `bigint` | `bigint` | `integer` |
| `f64` | `double precision` | `double` | `real` |
| `decimal` | `numeric` | `decimal` | `text` |
| `bigint` | `numeric` | `decimal(65)` | `text` |
| `string` | `text`, `varchar` | `varchar`, `text` | `text` |
| `Bytes` | `bytea` | `blob` | `blob` |
| `Timestamp` | `timestamptz` | `timestamp(6)` in UTC | `text` RFC 3339 |
| `PlainDate` | `date` | `date` | `text` ISO date |
| `PlainTime` | `time` | `time(6)` | `text` |
| `PlainDateTime` | `timestamp` | `datetime(6)` | `text` |
| `JsonValue` and object types marked `json` | `jsonb` | `json` | `text` |
| `T[]` | arrays | JSON | JSON text |
| `null` and `undefined` | `NULL` | `NULL` | `NULL` |
