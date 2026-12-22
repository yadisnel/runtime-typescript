# Implementation plan: 028 `rt:time`

**Branch**: `028-rt-time` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

TypeScript calendar logic over zone tables generated in Rust.

## Technical context

- Languages: rt TypeScript and Rust.
- Data: IANA tzdata at a pinned release.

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
std/time/{mod.ts, duration.ts, instant.ts, timestamp.ts, plain.ts, zoned.ts, zone.ts, format.ts, http.ts, tests/}
crates/rt-tz/src/{lib.rs, posix.rs, packed.rs, tzdata.rs}  crates/rt-tzgen/
```

## Performance budget

SC-002, SC-003.

## Complexity tracking

None.
