# Tasks: 036 `rt:sql` and its drivers

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: copied and imported code (D-046)

- [ ] T001 `crates/rt-sqlite`: SQLite amalgamation at a pinned release with its SHA-256, built by `build.rs` with the image's C compiler and no build crate; its declarations written by hand in `src/ffi.rs` (FR-009)

The Rust and the C of T001 are in `crates/rt-sqlite`, with a safe connection over the declarations, and their tests pass on
macOS. T001 still needs a run in the Linux image: the tests on both targets and a static program that links musl.

## Phase 2: tests first
- [ ] T002 [US1] `crates/rtc-tests/sql/` injection corpus and `sql::*` diagnostics; fail first (FR-002)
- [ ] T003 [US2] `std/sql/tests/`: shared driver suite against PostgreSQL, MySQL, MariaDB and SQLite in Docker; fail first (FR-003, FR-004, FR-005)

## Phase 3: the modules
- [ ] T004 [US1] `std/sql/`: `sql`, `SqlQuery.prototype.then`, `SqlQuery.prototype.one`, `SqlQuery.prototype.maybeOne`, `SqlQuery.prototype.exec`, `SqlQuery.prototype.stream`, `SqlQuery.prototype.on`, `sql.id`, `sql.join`, `sql.fragment`, `sql.values`, `sql.in`, `transaction`, `Transaction.prototype.sql` (FR-001, FR-002, FR-003, FR-005)
- [ ] T005 [US1] `std/sql/`: `Transaction.prototype.savepoint`, `database`, `Database.prototype.sql`, `Database.prototype.transaction`, `Database.prototype.close`, `Database.prototype.stats`, `migrate`, `migrationStatus`, `SqlError`, `SqlValue` (FR-001, FR-003, FR-004, FR-005, FR-006)
- [ ] T006 [US2] `std/postgres/` and `crates/rt-std-sql/src/postgres/`: `postgres.connect`, `postgres.listen`, `postgres.notify`, `postgres.copyFrom`, `postgres.copyTo` (FR-001, FR-007)
- [ ] T007 [US3] `std/mysql/` and `crates/rt-std-sql/src/mysql/`: `mysql.connect` (FR-001, FR-008)
- [ ] T008 [US3] `std/sqlite/` and `crates/rt-std-sql/src/sqlite.rs`: `sqlite.open`, `sqlite.backup` (FR-001, FR-009)
- [ ] T009 `crates/rtc-types/src/sql_check.rs`: the compile-time rules of `sql` (FR-002)
- [ ] T010 `crates/rt-std-sql/src/decode.rs`: row decoding generated per row type (FR-003)
- [x] T011 `crates/rt-std-sql/src/pool.rs`: per-core pools and signal-aware waits (FR-004)
- [ ] T012 `std/sql/migrate.ts`: migrations with checksums and advisory locks, run before readiness (FR-006)
- [ ] T013 `std/sql/telemetry.ts`: spans and metrics per statement fingerprint (FR-010)

The Rust part of T006, T007, T008 and T010 is in `crates/rt-std-sql`, without sockets: `postgres/` and `mysql/` give the bytes to
write and the events of a connection, and `decode.rs` puts a row in the fields of a row type.
`sqlite.rs` opens a database and maps its values, and the copy of a database is `Connection::backup` of `rt-sqlite`. T008
still needs `std/sqlite/` and its calls on the blocking pool. T006 and T007 still need
`std/postgres/`, `std/mysql/` and a run against the servers of T003. T010 needs the compiler to write the fields of each row
type. The targets of T020 exist with their corpora, and their 24 hours are still to run.

## SQL checked against the schema

- [ ] T014 [US4] diagnostic programs for each `sql::` code against PostgreSQL, MySQL and SQLite; fail first (FR-014, SC-004)
- [ ] T015 [US4] `crates/rtc-sql` and `crates/rt-cli/src/cmd/sql.rs`: `rt sql prepare`, `checked queries`, `inferred rows`, `rt sql schema`, `rt sql diff`, `rt sql new` (FR-011, FR-012, FR-014, FR-015, FR-016)
- [ ] T016 `crates/rtc-sql/src/records.rs`: prepare without execution on scratch schemas (FR-012)
- [ ] T017 `crates/rtc-sql/src/records.rs`: record keys and the unchecked-fragment warning (FR-013)
- [ ] T018 `crates/rt-cli/src/cmd/sql.rs`: offline check in CI (FR-016)
- [ ] T019 `docs/tracking.md`: prepare speed and inference comparison (SC-005, SC-006)

## Fuzzing (D-054)

- [ ] T020 `fuzz/targets/pg_backend_messages.rs`, `mysql_packets.rs`, with seed corpora, run by `cargo xtask fuzz` for 24 hours on both architectures before closing (FR-001)
## Phase 4: closing
- [ ] T021 M4, once 057 exists: `bench/scenarios/db/`: TechEmpower database scenarios through 057 (SC-002)
- [ ] T022 coverage of `std/sql/` and `rt-std-sql` at 95 % (SC-001, SC-003)

