# Specification 036: `rt:sql` and its drivers

**Branch**: `036-rt-sql-and-drivers` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M2 · **Source**: design document sections 6.3, 13.3 (only parameterized SQL) and the `rt:sql` row of 12.1; decision D-026; review against modern frameworks (D-039); compile-time checked queries of sqlx and typed query builders such as Drizzle and Kysely; design document section 6.3 and 13.3; decisions D-045.

## Summary

`rt:sql` is the common interface to relational databases: the tagged template `sql` sends every interpolated value as
a bound parameter and decodes rows into the declared row type with validation, so SQL injection does not compile.
It has single-row helpers, streaming, transactions with retries, composable fragments for dynamic queries, safe
identifiers and migrations. The drivers are `rt:postgres` and `rt:mysql`, written in Rust without I/O over the
engine's sockets with a pool per core, and `rt:sqlite`, with SQLite bundled and run on the blocking pool.


`rt:sql` (036) types rows by the declared `Row` and validates them at run time. Modern stacks catch a misspelled column
or a wrong type at build time and infer row types from the schema. This specification adds that without a query
builder: `rt sql prepare` records the types of every query against the migrated development database, the build checks
queries offline against those records, row types are inferred when not declared, table types are generated, and
migrations get commands to create and diff them.

## User stories

### Story 1: queries that cannot be injected (P1)

As a developer, I want ``sql<User>`select * from users where id = ${id}` `` to send `id` as a parameter and return typed rows.

Independent test: the injection corpus: every attempt to build SQL text by concatenation fails at compile time; every interpolation reaches the server as a parameter (checked in the protocol trace).

Acceptance scenarios:

1. Given ``sql`select * from t where name = '${name}'` ``, when compiled, then the diagnostic is `sql::quoted-parameter`: the quotes are not needed and would make the parameter part of the text.
2. Given `db.sql("select " + col)` (a string call), then the diagnostic is `sql::concatenation`.

### Story 2: PostgreSQL first (P1)

As a developer of the M2 example, I want PostgreSQL with pools per core, transactions and migrations.

Independent test: the `rest-api` example against PostgreSQL 17 in Docker.

### Story 3: MySQL and SQLite (P2)

As a developer, I want the same API on MySQL and SQLite.

Independent test: the shared driver suite runs on the three databases.

### Story 4: a misspelled column fails the build (P1)

As a developer, I want `select nmae from users` to fail before it reaches production.

Independent test: a project with prepared records; a wrong column, a wrong parameter type and a wrong row type each fail `rt check`.

Acceptance scenarios:

1. Given ``sql<{ id: i64 }>`select id, name from users` ``, when checked, then `sql::row-mismatch` says the row type lacks `name`.

## Requirements

### Functional requirements

- **FR-001**: Every symbol of the four contracts exists with its behaviour.
- **FR-002**: Every interpolation of `sql` and `sql.fragment` is a bound parameter; the only ways to add SQL text are template literals of `sql`, `sql.fragment`, `sql.id`, `sql.join`, `sql.values` and `sql.in`; anything else is `sql::concatenation` at compile time.
- **FR-003**: Rows decode by column name into the row type with the mapping of `contracts/type-mapping.md`; a missing column or a wrong type is `SqlError` `ERR_SQL_DECODE` naming the column; extra columns are ignored.
- **FR-004**: Each core has its own pool per database; connections never move between cores; waiting for a connection respects the request's signal.
- **FR-005**: Transactions commit, roll back and retry as the contract says; nested calls use savepoints.
- **FR-006**: Migrations apply in order with checksums under an advisory lock on core 0, before the server reports ready (054).
- **FR-007**: The PostgreSQL driver implements protocol 3.0 with SCRAM-SHA-256, TLS, the extended protocol, a statement cache, pipelining, binary formats, `LISTEN`/`NOTIFY` and `COPY`.
- **FR-008**: The MySQL driver implements the client/server protocol with the authentication plugins of the contract, TLS and prepared statements.
- **FR-009**: The SQLite driver uses one WAL connection per core on the blocking pool with `busy_timeout`.
- **FR-010**: Queries carry trace spans and metrics (053): duration histogram per statement fingerprint, errors, pool waits.
- **FR-011**: Every entry of `contracts/api-typed-sql.md` exists with its behaviour.
- **FR-012**: `rt sql prepare` uses the drivers' prepare step (PostgreSQL `Parse` and `Describe`, MySQL `COM_STMT_PREPARE`, SQLite `sqlite3_prepare_v3`) on a scratch schema migrated from `migrations/`; nothing is executed.
- **FR-013**: Records are keyed by the hash of the query text after composition of static fragments; dynamic fragments (`sql.id`, `sql.join` with run-time parts) make the query unchecked, with the `lint::sql-unchecked` warning.
- **FR-014**: The build checks every recorded query and infers row types with nullability; a query without a record when records exist is `sql::not-prepared`.
- **FR-015**: `rt sql schema`, `rt sql diff` and `rt sql new` follow the contract; generated migrations are never applied without review.
- **FR-016**: `rt sql prepare --check` runs in CI without a database when records are current.

### Success criteria

- **SC-001**: Every symbol has tests on PostgreSQL 17, MySQL 8.4, MariaDB 11 and SQLite 3 in Docker.
- **SC-002**: TechEmpower single query and fortunes at least 90 % of axum with `tokio-postgres` on the same machine (057).
- **SC-003**: The injection corpus: 100 % compile-time rejections; zero values sent as text in protocol traces.
- **SC-004**: Every diagnostic has a failing program; the `rest-api` example builds with every query checked.
- **SC-005**: `rt sql prepare` on 200 queries under 5 s against a local PostgreSQL.
- **SC-006**: Inferred row types match the declared ones for every query of the examples.

## Edge cases

- A connection lost mid-transaction: `SqlError` `ERR_SQL_CONNECTION`; the transaction is not retried unless the error is before `BEGIN` finished.
- `i64` column values beyond 2^53: exact (D-016).
- A query cancelled by the request signal: PostgreSQL `CancelRequest` sent; MySQL `KILL QUERY` on a side connection.
- A query whose result depends on a run-time fragment: unchecked with a warning.
- A view or function result without nullability information: columns are nullable.
