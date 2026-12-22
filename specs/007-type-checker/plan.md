# Implementation plan: 007 Type checker

**Branch**: `007-type-checker` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

The checker is a library without I/O in `crates/rtc-types`: binder (scopes and symbols), type interner, checker of
declarations and expressions with contextual typing, control-flow narrowing, relation checks (assignability,
comparability, identity) with caches, generic inference, and the typed IR builder. Its design follows the published
architecture of the official compiler (binder, checker, control-flow graph) so that results agree; no code of the
official compiler is copied. Agreement is measured continuously by `cargo xtask tsc-agree`.

## Technical context

- Language: Rust.
- Testing: rt corpus, selected official conformance tests, the agreement gate, benchmarks on `examples/modules-200`.
- Reference: the official TypeScript compiler at the pinned version, run only by `tsc-agree`.

## Constitution check

| Principle | Result | Note |
| --- | --- | --- |
| I. Strict mode | Complies | Accepted programs are valid TypeScript (SC-001) |
| II. One core | n/a | |
| III. One compiler | Complies | |
| IV. Linux | Complies | |
| V. Batteries | n/a | |
| VI. Secure | n/a | |
| VII. Verification first | Complies | Corpora and agreement gate first |
| VIII. Performance | Complies | SC-003 |
| IX. No third-party dependencies | Complies | Workspace crates only (D-046) |
| X. Nothing deferred | Complies | Milestone coverage closes with the whole subset |

## Structure

```text
crates/rtc-types/src/{binder.rs, intern.rs, check_decl.rs, check_expr.rs, contextual.rs, flow.rs, relate.rs,
                      infer.rs, generics.rs, classes.rs, jsx.rs, decorators.rs, strict_rules.rs, codes.rs, ir.rs,
                      summary.rs, links.rs, late.rs}
crates/rtc-types/conformance/{selection.tsv, known-differences.md}
crates/xtask/src/tsc_agree.rs
```

## Performance budget

SC-003: 250 ms full, 50 ms incremental, for 200 modules on 8 cores.

## Complexity tracking

| Item | Why it is needed | Simpler alternative rejected because |
| --- | --- | --- |
| Own checker | AOT needs concrete types for every expression and strict rules; the official compiler is not embeddable without Node | Embedding the official compiler needs a JavaScript engine in the toolchain |
