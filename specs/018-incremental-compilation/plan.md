# Implementation plan: 018 Incremental compilation and cache

**Branch**: `018-incremental-compilation` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

`rtc-cache` provides the store; `rtc-driver` orchestrates the stages and asks the cache before each one. The 300 ms
budget is split: watch and decide 10 ms, parse and check 50 ms, analysis 60 ms, lowering and Cranelift 60 ms, link
80 ms, restart and handover 40 ms.

## Technical context

- Language: Rust.
- Testing: driver tests on in-memory projects with cache statistics, corruption tests, the `dev-cycle` benchmark.

## Constitution check

| Principle | Result | Note |
| --- | --- | --- |
| I to II | n/a | |
| III. One compiler | Complies | Cached objects are the compiler's normal output |
| IV. Linux | Complies | |
| V to VI | n/a | |
| VII. Verification first | Complies | |
| VIII. Performance | Complies | SC-001, SC-002 |
| IX. No third-party dependencies | Complies | Workspace crates only (D-046) |
| X. Nothing deferred | Complies | |

## Structure

```text
crates/rtc-cache/src/{lib.rs, key.rs, store.rs, trim.rs}
crates/rtc-driver/src/{lib.rs, stages.rs, timings.rs}
```

## Performance budget

The split above; SC-001 and SC-002.

## Complexity tracking

None.
