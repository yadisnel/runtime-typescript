# Implementation plan: 058 Toolchain distribution

**Branch**: `058-toolchain-distribution` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

Build and publication in `xtask`; installation in a POSIX shell script; upgrade in the CLI.

## Technical context

- Languages: Rust and POSIX shell.
- Tools: GitHub releases through `gh`, Vault.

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
scripts/install.sh
crates/xtask/src/{toolchain.rs, release.rs, sign.rs}
crates/rt-cli/src/cmd/upgrade.rs
```

## Performance budget

Archive under 120 MB compressed per host.

## Complexity tracking

None.
