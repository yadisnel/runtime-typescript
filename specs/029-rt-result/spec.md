# Specification 029: `rt:result`

**Branch**: `029-rt-result` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M1 · **Source**: design document section 3.4 and the `rt:result` row of 12.1; decision D-011.

## Summary

`rt:result` has `Result<T, E>` and `Option<T>` for hot paths where an exception would be the normal outcome, with
no allocation and no unwinding: both are discriminated unions the compiler lays out in registers. The `try…` variants of
the standard library return `Result` (D-011).

## User stories

### Story 1: errors as values on hot paths (P1)

As a developer of a parser, I want to return errors as values without paying for exceptions.

Independent test: a benchmark of 10^7 failing parses with `tryParse` against `parse` with `try`.

Acceptance scenarios:

1. Given `i32.tryParse("x")`, then the result is `err` with code `ERR_NUM_PARSE` and no exception is thrown.

## Requirements

### Functional requirements

- **FR-001**: Every symbol of `contracts/api-rt-result.md` exists with its behaviour.
- **FR-002**: `Result` and `Option` are discriminated unions laid out without boxing when their payloads fit in 16 bytes (010).
- **FR-003**: Every method inlines; `match` with literal arms compiles to a branch.
- **FR-004**: `unwrap` and `expect` throw with code `ERR_UNWRAP`.

### Success criteria

- **SC-001**: Every symbol has tests.
- **SC-002**: A failing `tryParse` costs under 5 ns, at least 100 times less than a thrown and caught error.

## Edge cases

- `Result<void, E>`: `ok()` with no argument is accepted.
- `Option<undefined>`: rejected with `type::option-undefined`, as it would be ambiguous.
