# Implementation plan: 012 Cranelift code generation

**Branch**: `012-codegen-cranelift` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

`rtc-codegen-cranelift` implements the back-end trait. It translates each IR function with `cranelift-frontend`, defines
data objects for read-only values and tables, and writes objects with `cranelift-object`. Exception edges use
`try_call`; the LSDA writer lives in `rtc-codegen-common`.

## Technical context

- Language: Rust; Cranelift imported as `rtc-cranelift` with `regalloc2` and `target-lexicon`, its code generators as
  `rtc-cranelift-gen`, and the writers of `object` and `gimli` as `rt-object` and `rt-dwarf` (D-051, D-063).
- Testing: one IR file per instruction family, with the calls it makes and what they give, executed by
  `rtc-codegen-harness` with `rt-abi` (D-064); the programs of 009 executed the same way; tests that read the objects of
  both targets; plus the suites.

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
crates/rtc-codegen-common/src/{backend.rs, layout.rs, data.rs, lsda.rs, rt_lines.rs, type_tables.rs}
crates/rtc-codegen-cranelift/src/{lib.rs, isa.rs, func.rs, insts.rs, memory.rs, unions.rs, calls.rs, exceptions.rs}
crates/rtc-codegen-cranelift/src/{object.rs, program.rs, clif.rs}
crates/rtc-codegen-cranelift/tests/{insts/, object.rs}
crates/rtc-codegen-harness/    (loads the objects in the process of a test, D-064)
crates/rtc-cranelift/          (the compiler library)
crates/rtc-cranelift-gen/      (its code generators, a build dependency)
crates/rt-object/, crates/rt-dwarf/
```

## Performance budget

SC-002: 30 ms per 300-line module on one core.

## Complexity tracking

None.
