# Implementation plan: 036 `rt:sql` and its drivers

**Branch**: `036-rt-sql-and-drivers` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

TypeScript API and generated decoders over protocol state machines in Rust driven by the engine's sockets.

## Technical context

- Languages: rt TypeScript and Rust; SQLite amalgamation in `rt-sqlite` (D-051).
- Testing: databases in Docker.

## Constitution check

| Principle | Result | Note |
| --- | --- | --- |
| I. Strict mode | Complies | Every symbol has a static type |
| II. One core | Complies | State per core; nothing shared mutable |
| III. One compiler | Complies | Tests run in development and release builds |
| IV. Linux | Complies | Both targets |
| V. Batteries | Complies | Module of the standard library |
| VI. Secure | Complies | Inputs validated; errors with stable codes |
| VII. Verification first | Complies | Tests of each symbol before it |
| VIII. Performance | Complies | Budget below |
| IX. No third-party dependencies | Complies | Workspace crates only (D-046) |
| X. Nothing deferred | Complies |  |

## Structure

```text
std/sql/  std/postgres/  std/mysql/  std/sqlite/
crates/rt-std-sql/src/{value.rs, row.rs, decode.rs, pool.rs, postgres/, mysql/, sqlite.rs}
crates/rtc-types/src/sql_check.rs
crates/rtc-sql/src/{records.rs, check.rs, infer.rs}
crates/rt-cli/src/cmd/sql.rs
crates/rt-sqlite/
fuzz/targets/{pg_backend_messages.rs, mysql_packets.rs}
```

## Performance budget

SC-002.

SQL checked against the schema: SC-005.

## Complexity tracking

None.
