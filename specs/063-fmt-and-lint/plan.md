# Implementation plan: 063 `rt fmt` and `rt lint`

**Branch**: `063-fmt-and-lint` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

A pretty printer over SWC's AST and lint passes over the typed IR.

## Technical context

- Language: Rust.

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
crates/rt-fmt/src/{lib.rs, doc.rs, render.rs, comments.rs, source.rs, same.rs, print/}
crates/rt-lint/src/{lib.rs, module.rs, names.rs, nodes.rs, words.rs, rules/}
crates/rt-cli/src/{linted.rs, cmd/fmt.rs, cmd/lint.rs, cmd/fix.rs}
crates/xtask/src/gates.rs
```

## Performance budget

SC-003.

## Complexity tracking

None.
