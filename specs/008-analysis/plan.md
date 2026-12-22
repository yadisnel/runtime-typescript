# Implementation plan: 008 Analysis

**Branch**: `008-analysis` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

`rtc-analysis` runs whole-program passes in a fixed order: reachability, monomorphization, shapes, devirtualization,
inlining decisions, integer inference, escape analysis, purity, loop concatenation, dead code. Each pass reads the typed
IR and writes annotation tables keyed by node id; none mutates the IR, so the passes are tested one by one. The
arena-store check of FR-006 is a lowering of 009 enabled by the build mode.

## Technical context

- Language: Rust, no I/O.
- Testing: per-pass unit tests on small programs, a soundness corpus for escape analysis, benchmarks.

## Constitution check

| Principle | Result | Note |
| --- | --- | --- |
| I. Strict mode | Complies | Relies on fixed shapes |
| II. One core | Complies | Arena per request and core; heap per core |
| III. One compiler | Complies | Same annotations in development and release |
| IV. Linux | Complies | |
| V. Batteries | n/a | |
| VI. Secure | Complies | Development check of arena escapes |
| VII. Verification first | Complies | Soundness corpus first |
| VIII. Performance | Complies | SC-001, SC-002, SC-004 |
| IX. No third-party dependencies | Complies | Workspace crates only (D-046) |
| X. Nothing deferred | Complies | |

## Structure

```text
crates/rtc-analysis/src/{model.rs, collect.rs, uses.rs, reach.rs, compat.rs, subst.rs, mono.rs, inspect.rs, shapes.rs,
                         layout.rs, repr.rs, natives.rs, devirt.rs, inline.rs, int_infer.rs, purity.rs, concat.rs,
                         dce.rs, explain.rs, parallel.rs, lib.rs}
crates/rtc-analysis/src/escape/{lower.rs, lower_calls.rs, patterns.rs, ops.rs, build.rs, graph.rs, summary.rs,
                                facts.rs, mod.rs}
crates/rtc-tests/analysis/escape-soundness/
```

## Performance budget

SC-004: 200 ms for 200 modules.

## Complexity tracking

None.
