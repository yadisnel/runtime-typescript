# Implementation plan: 017 Debugging and stack traces

**Branch**: `017-debugging-and-stack-traces` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

DWARF is written by Cranelift's and LLVM's debug info support from the IR spans and the type table, with `gimli` for the
parts rt writes itself (type descriptions in Cranelift builds). `.rt_lines` is produced by `rtc-codegen-common` (012)
and read by `rt-abi/src/symbolize.rs`.

## Technical context

- Language: Rust; Python for the `gdb` printers.
- Testing: scripted debugger sessions in the Linux image, `perf` runs, size checks.

## Constitution check

| Principle | Result | Note |
| --- | --- | --- |
| I. Strict mode | n/a | |
| II. One core | Complies | `SIGQUIT` dump per core |
| III. One compiler | Complies | Same information from both back ends |
| IV. Linux | Complies | `gdb`, `lldb`, `perf` |
| V. Batteries | n/a | |
| VI. Secure | Complies | No source code embedded, only paths and lines |
| VII. Verification first | Complies | |
| VIII. Performance | Complies | SC-003 |
| IX. No third-party dependencies | Complies | Workspace crates only (D-046) |
| X. Nothing deferred | Complies | |

## Structure

```text
crates/rtc-codegen-common/src/{dwarf.rs, rt_lines.rs}
crates/rt-abi/src/symbolize.rs
crates/rt-runtime/src/sigquit.rs
toolchain/debug/{rt_gdb.py, rt_lldb.py}
crates/rt-cli/src/cmd/debug.rs
```

## Performance budget

SC-003.

## Complexity tracking

None.
