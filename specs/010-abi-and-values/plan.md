# Implementation plan: 010 ABI and value representation

**Branch**: `010-abi-and-values` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

`rt-abi` holds the layouts as Rust types with `#[repr(C)]`, the runtime functions and their tests. The object header and
the core context are in `rt-gc`, which `rt-abi` stands on (D-061). The compiler reads the
same layout rules from `rtc-analysis/src/layout.rs`, and a test generates a program per layout row that writes values
from TypeScript and reads them from Rust.

## Technical context

- Language: Rust; `unsafe` allowed in `rt-abi` with `// SAFETY:` comments; Miri on the modules without FFI.
- Testing: layout tests on both targets and both back ends, symbol list test, Miri.

## Constitution check

| Principle | Result | Note |
| --- | --- | --- |
| I. Strict mode | Complies | Fixed layouts follow fixed shapes |
| II. One core | Complies | Core context per thread |
| III. One compiler | Complies | One ABI for both back ends |
| IV. Linux | Complies | System V and AAPCS64 |
| V. Batteries | n/a | |
| VI. Secure | Complies | Checked casts and assertions through the runtime |
| VII. Verification first | Complies | |
| VIII. Performance | Complies | SC-003 |
| IX. No third-party dependencies | Complies | Workspace crates only (D-046) |
| X. Nothing deferred | Complies | |

## Structure

```text
crates/rt-abi/src/{lib.rs, layouts.rs, alloc.rs, array.rs, string.rs, num_format.rs, num_parse.rs,
                   bigint.rs, decimal.rs, promise.rs, microtasks.rs,
                   string_object.rs, entry.rs, error.rs, unwind.rs, lsda.rs, trace.rs, preempt.rs, fail.rs}
crates/rt-gc/src/{header.rs, object.rs, core_ctx.rs, core_tls.rs}
crates/rt-abi/tests/{layouts.rs, bigint.rs, symbols.rs, ends.rs, entry_points/}
```

## Performance budget

SC-003: runtime calls cost a C call.

## Complexity tracking

None.
