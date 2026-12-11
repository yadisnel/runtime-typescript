# Implementation plan: 009 IR and lowering

**Branch**: `009-ir-and-lowering` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

`rtc-ir` defines the IR, printer, parser and verifier. `rtc-lower` turns the annotated typed IR into it, one module per
construct family. The async transform runs after all other lowerings, on the IR, so it sees plain control flow: it
computes liveness across `suspend` points and builds the state struct. Preemption points reuse the engine's thread
context switching for synchronous code (the engine's `thread_impl.rs`), so a synchronous loop can yield without being
rewritten as a state machine.

## Technical context

- Language: Rust, no I/O.
- Testing: IR text tests per rule, round-trip property tests, verifier corpus, runtime tests for scheduling semantics.

## Constitution check

| Principle | Result | Note |
| --- | --- | --- |
| I. Strict mode | Complies | |
| II. One core | Complies | Preemption keeps a core responsive |
| III. One compiler | Complies | One IR for all back ends |
| IV. Linux | Complies | |
| V. Batteries | n/a | |
| VI. Secure | Complies | Arena checks in development |
| VII. Verification first | Complies | Expected IR before each rule |
| VIII. Performance | Complies | SC-002, SC-003 |
| IX. No third-party dependencies | Complies | Workspace crates only (D-046) |
| X. Nothing deferred | Complies | |

## Structure

```text
crates/rtc-ir/src/{types.rs, inst.rs, func.rs, printer.rs, parser.rs, verify.rs}
crates/rtc-lower/src/{lib.rs, exprs.rs, stmts.rs, classes.rs, closures.rs, destructure.rs, iter.rs, exceptions.rs,
                      async_sm.rs, generators.rs, preempt.rs, alloc.rs, modules.rs, strings.rs, overflow.rs,
                      arena_check.rs, js_lowering.rs}
crates/rtc-tests/lower/<rule>.ts + <rule>.ir
```

## Performance budget

Lowering of `examples/modules-200` under 100 ms on 8 host cores; SC-002 and SC-003 at run time.

## Complexity tracking

| Item | Why it is needed | Simpler alternative rejected because |
| --- | --- | --- |
| Stack switching for synchronous preemption | Long synchronous loops must yield without rewriting every caller as a state machine | Rewriting every function into a state machine costs every call |
