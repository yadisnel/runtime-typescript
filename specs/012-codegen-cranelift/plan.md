# Implementation plan: 012 Cranelift code generation

**Branch**: `012-codegen-cranelift` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

`rtc-codegen-cranelift` implements the back-end trait. It translates each IR function with `cranelift-frontend`, defines
data objects for read-only values and tables, and writes objects with `cranelift-object`. Exception edges use
`try_call`; the LSDA writer lives in `rtc-codegen-common`.

## Technical context

- Language: Rust; Cranelift imported as `rtc-cranelift` with `regalloc2` and `target-lexicon`, its code generators as
  `rtc-cranelift-gen`, and the writers of `object` and `gimli` as `rt-object` and `rt-dwarf` (D-051, D-063).
- Testing: one IR test per instruction executed through a small harness that links with `rt-abi`, plus the suites.

## Constitution check

| Principle | Result | Note |
| --- | --- | --- |
| I. Strict mode | n/a | |
| II. One core | n/a | |
| III. One compiler | Complies | Same IR as release; suites pass on both back ends |
| IV. Linux | Complies | x86_64 and aarch64 |
| V. Batteries | n/a | |
| VI. Secure | Complies | Checked arithmetic in development |
| VII. Verification first | Complies | Instruction tests first |
| VIII. Performance | Complies | SC-002 |
| IX. No third-party dependencies | Complies | Workspace crates only (D-046) |
| X. Nothing deferred | Complies | |

## Structure

```text
crates/rtc-codegen-common/src/{lsda.rs, rt_lines.rs, type_tables.rs, data.rs}
crates/rtc-codegen-cranelift/src/{lib.rs, func.rs, insts.rs, calls.rs, exceptions.rs, data.rs, object.rs}
crates/rtc-codegen-cranelift/tests/insts/
crates/rtc-cranelift/          (the compiler library)
crates/rtc-cranelift-gen/      (its code generators, a build dependency)
crates/rt-object/, crates/rt-dwarf/
```

## Performance budget

SC-002: 30 ms per 300-line module on one core.

## Complexity tracking

None.
