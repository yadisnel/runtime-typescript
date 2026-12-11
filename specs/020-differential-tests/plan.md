# Implementation plan: 020 Differential tests

**Branch**: `020-differential-tests` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

The runner and the generator live in `crates/xtask`; the corpora and shims in `crates/rtc-tests/differential/`. The gate
of the constitution runs the corpora and 10,000 generated programs.

## Technical context

- Languages: Rust (runner, generator), rt TypeScript (corpora, shims).
- Reference: Node.js 24 LTS, pinned (D-023).

## Constitution check

| Principle | Result | Note |
| --- | --- | --- |
| I. Strict mode | Complies | Divergences documented and tested |
| III. One compiler | Complies | Both builds compared |
| VII. Verification first | Complies | |
| IX. No third-party dependencies | Complies | Workspace crates only (D-046) |
| Others | n/a | |

## Structure

```text
crates/xtask/src/differential/{runner.rs, generator.rs, minimize.rs}
crates/rtc-tests/differential/<area>/  shims/  divergences/  found/
```

## Performance budget

The gate (corpora and 10,000 generated programs) under 10 minutes on 16 cores.

## Complexity tracking

None.
