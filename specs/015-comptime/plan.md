# Implementation plan: 015 Compile-time evaluation

**Branch**: `015-comptime` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

`rtc-comptime` finds `comptime` calls in the checked program, checks captures and result types, builds the worker program with
Cranelift, runs it confined and puts the results in the IR of the program as constants. The confinement code
lives in `rt-cli/src/sandbox.rs` (Landlock, seccomp, rlimits).

## Technical context

- Languages: Rust for the compiler side and sandbox; rt TypeScript for the closures.
- Linux features: Landlock ABI 1 or later (kernel 5.13+, present on 5.15), seccomp BPF.

## Constitution check

| Principle | Result | Note |
| --- | --- | --- |
| I. Strict mode | Complies | Replaces dynamic metaprogramming |
| II. One core | Complies | Results shared read-only |
| III. One compiler | Complies | Same compiler runs `comptime` |
| IV. Linux | Complies | Landlock and seccomp |
| V. Batteries | n/a | |
| VI. Secure | Complies | Confinement, no network, declared reads |
| VII. Verification first | Complies | Denials tested first |
| VIII. Performance | Complies | SC-002 |
| IX. No third-party dependencies | Complies | Workspace crates only (D-046) |
| X. Nothing deferred | Complies | |

## Structure

```text
crates/rtc-comptime/src/{lib.rs, find.rs, check.rs, trim.rs, worker.rs, serialize.rs, embed.rs, cache.rs}
crates/rt-cli/src/sandbox.rs
std/comptime/ (the fixed clock, seeded random and denial shims)
```

## Performance budget

SC-002: cache hit under 1 ms.

## Complexity tracking

None.
