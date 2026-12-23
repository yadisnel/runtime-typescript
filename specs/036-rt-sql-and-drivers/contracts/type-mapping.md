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

A number goes into a field of another type only when it is the same number: an integer of the database into `i32` when it
fits, into `f64` up to 2^53, and into `decimal` and `bigint`. The largest values of `bigint unsigned` of MySQL are
`decimal` or `bigint`. A result with two columns of the name of a field is `ERR_SQL_DECODE`, because nothing says which one
is right.

rt writes the dates of SQLite with six decimals of a second (`2010-10-17T01:02:03.000000Z`), so their texts have the order
of the moments. A year before 0 or after 9999, a `NaN` and a time outside the day are an error, because SQLite would keep
something else. It reads the dates of other programs too: with a space for the `T`, fewer decimals, no seconds or another
zone. A `Timestamp` without a zone is in UTC, as that of `current_timestamp`.
