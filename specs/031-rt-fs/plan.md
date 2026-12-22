# Implementation plan: 031 `rt:fs`

**Branch**: `031-rt-fs` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

TypeScript API over the engine's file layer and the blocking pool.

## Technical context

- Languages: rt TypeScript and Rust.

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
std/fs/{mod.ts, file.ts, dir.ts, path.ts, temp.ts, watch.ts, tests/}
crates/rt-std-fs/src/{ops.rs, write.rs, temp.rs, watch.rs, error.rs}   on every system
crates/rt-std-fs/src/{disk.rs, watching.rs}                           on Linux
crates/rt-engine/src/engine/core/cached_file.rs
```

`ops`, `write` and `temp` have functions that block, and `disk` makes them futures of a core. With `io_uring` the bytes of
a whole file go through `CachedFile` of the engine in blocks of 128 KiB, and the pool only opens, sends to the disk and
renames. With the other backends one call of the pool does all of it, because their buffered I/O stops the reactor.

`watch` is the logic of the watcher, without system calls, and `watching` joins it to the inotify of the engine. A test
runs the logic against a model of a file system whose events arrive late.

## Performance budget

SC-002, SC-003.

## Complexity tracking

None.
