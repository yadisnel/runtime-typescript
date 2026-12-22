# Implementation plan: 059 Dependencies

**Branch**: `059-dependencies` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

`rt-pkg` resolves and fetches; the CLI exposes the commands.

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
crates/rt-pkg/src/{pubgrub.rs, registry.rs, git.rs, lock.rs, archive.rs, audit.rs}
crates/rt-cli/src/cmd/deps.rs
crates/rt-pkg/src/workspace.rs
crates/rtc-resolve/src/{boundaries.rs, exports.rs}
crates/rt-cli/src/cmd/{module.rs, tree.rs}
crates/rt-project/templates/module/{hexagonal, plain}/
```

## Performance budget

SC-003.

Workspaces and module boundaries: SC-005.

## Complexity tracking

None.
