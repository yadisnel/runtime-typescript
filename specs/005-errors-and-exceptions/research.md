# Research: 005 Errors and exceptions

## R1. Table-based unwinding

- Decision: Itanium-style two-phase unwinding with `.eh_frame`, an LSDA per function and an own personality routine.
- Reason: zero cost on the normal path, the standard on Linux, supported by Cranelift's exception support (`try_call`,
  confirmed against the imported source at T004) and by LLVM's `invoke` and `landingpad`.

## R2. Stack capture by frame pointers

- Decision: frame pointers in every generated function and in the runtime; capture walks them.
- Reason: walking frame pointers costs tens of nanoseconds; DWARF-based capture at every `new Error` would cost
  microseconds.

## R3. Async stack traces

- Decision: each async state machine records its parent continuation; the symbolizer appends awaiting frames.
- Reason: after an `await` the native stack only holds the reactor; the logical chain lives in the state machines.
