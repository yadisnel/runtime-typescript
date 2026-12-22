# Implementation plan: 040 CLI and project

**Branch**: `040-cli-and-project` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

The `rt` binary in `crates/rt-cli`, a thin driver over the compiler crates, with subcommands in separate modules loaded on demand.

## Technical context

- Language: Rust.
- Testing: e2e in the Linux image.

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
crates/rt-cli/src/{main.rs, args.rs, commands.rs, project.rs, disk.rs, pool.rs, analysis.rs, manifest.rs, schema.rs, lock.rs, cmd/{explain.rs, help.rs, version.rs, new.rs, init.rs, check.rs, build.rs, run.rs, clean.rs, doctor.rs, info.rs, completions.rs}}
crates/rt-project/templates/{minimal, api, fullstack}/
e2e/cli/
std/rtx/
crates/rt-cli/src/cmd/rtx.rs
crates/xtask/src/{check_rtx.rs, api_diff.rs}
```

## Performance budget

SC-004.

## Complexity tracking

None.
