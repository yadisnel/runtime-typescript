# Implementation plan: 003 Strict language

**Branch**: `003-strict-language` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

This specification is the reference the compiler specifications implement. Its own deliverables are the suite (an
accepted program, a rejected program with its `.expected` diagnostic and a `.fixed.ts` rewrite per row), the suite runner
of `cargo xtask strict-suite`, the `tsconfig.json` and `rt-env.d.ts` templates, and the per-core module initialization
rules, which the lowering implements. The suite grows with the milestones: M0 rows (functions, structs, arrays, strings,
the rejections that do not depend on classes), M1 rows (classes, generics, closures, async, exceptions, unions), M3 rows
(JSX, decorators, client `import()`).

## Technical context

- Language: TypeScript for the corpus; Rust for the runner in `crates/xtask/src/strict_suite.rs`.
- Dependencies: the official TypeScript compiler, pinned in `scripts/fetch-pinned.sh`, used only to check the corpus.
- Testing: the suite itself; the runner has unit tests.
- Platform: Linux, both targets.

## Constitution check

| Principle | Result | Note |
| --- | --- | --- |
| I. Strict mode | Complies | This specification defines it |
| II. One core, one world | Complies | FR-016 module state per core |
| III. One compiler | Complies | The suite runs in development and release |
| IV. Linux | Complies | Both targets |
| V. Batteries included | n/a | |
| VI. Secure by default | Complies | Checked non-null assertion, checked casts |
| VII. Verification first | Complies | A program per row before the compiler supports it |
| VIII. Measured performance | n/a | Measured by 008 to 012 |
| IX. No third-party dependencies | Complies | Workspace crates only (D-046) |
| X. Nothing deferred | Complies | Every row has a milestone |

## Structure

```text
crates/rtc-tests/strict/accepted/<row>.ts         + <row>.out (expected output)
crates/rtc-tests/strict/rejected/<code>.ts        + <code>.expected + <code>.fixed.ts
crates/xtask/src/strict_suite.rs
crates/rt-project/templates/new/tsconfig.json
crates/rt-project/templates/new/rt-env.d.ts
```

## Performance budget

The suite runs in under 120 s on 16 cores in development builds.

## Complexity tracking

None.
