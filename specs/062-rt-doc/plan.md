# Implementation plan: 062 `rt doc`

**Branch**: `062-rt-doc` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

Reads the typed IR of 007 and comments from SWC; writes HTML, JSON and OpenAPI.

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
crates/rt-doc/src/{lib.rs, html.rs, json.rs, openapi.rs, search.rs, examples.rs}
```

## Performance budget

SC-003.

## Complexity tracking

None.
