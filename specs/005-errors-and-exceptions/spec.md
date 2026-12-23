# Specification 005: Errors and exceptions

**Branch**: `005-errors-and-exceptions` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M1 · **Source**:
design document sections 3.4 and 7.6; decisions D-011, D-024.

## Summary

rt keeps exceptions because they are the idiom of TypeScript, with two restrictions from section 3.4: only values of
`Error` or its subclasses can be thrown, and an exception nobody catches in a request handler becomes a 500 response
without bringing the core down. Unwinding costs nothing on the path that does not throw: the compiler emits unwind
tables and landing pads, and the runtime has its own personality routine. A thrown error carries a stack trace with the
TypeScript file, line and column of each frame, captured as return addresses at construction and resolved only when
`stack` is read. This specification also fixes what happens to an error nobody catches in each place (request, server
task, stream, module initialization, `main`, a promise), and the convention of the stable `code` field that every
error of the standard library carries.

## User stories

### Story 1: throw and catch as in TypeScript (P1)

As a developer, I want `throw`, `try`, `catch` and `finally` to behave as in JavaScript, including through `await`, so
that error handling needs no new idiom.

Independent test: the exception corpus of 020 (nested `finally`, `return` inside `finally`, rethrow, errors across
`await`, `AggregateError` from `Promise.any`) equals the reference engine.

Acceptance scenarios:

1. Given an `async` function that awaits a rejected promise inside `try`, when it runs, then `catch` receives the
   error and `finally` runs once.
2. Given `throw "text"`, when compiled, then the diagnostic is `strict::throw-non-error` with `throw new Error("text")`
   as the rewrite.

### Story 2: no cost on the happy path (P1)

As a developer of hot code, I want `try` blocks to cost nothing when nothing throws, so that I do not avoid them for
speed.

Independent test: a loop of 10^8 calls inside `try` runs within 1 % of the same loop without `try`.

Acceptance scenarios:

1. Given a function with `try`, when its generated code is inspected, then the non-throwing path has no extra
   instruction compared with the function without `try`.

### Story 3: a failing request never brings a core down (P1)

As someone who runs an rt server, I want an uncaught exception in a handler to produce a 500 response and a log line
with the stack trace, so that one bad request does not affect the others.

Independent test: a route that throws on every tenth request under load; 10 % of responses are 500, the rest 200, the
core count stays the same and the log shows one entry per error with the TypeScript frames.

Acceptance scenarios:

1. Given a handler that throws `TypeError`, when a request reaches it, then the response is 500 with a body that
   contains no stack in release builds and the error message and stack in development builds, and the log entry has
   level `error`, the trace id, the route and the stack.
2. Given a handler that throws after it started streaming the body, when it throws, then the connection is closed
   abruptly (HTTP/1.1 without a final chunk, HTTP/2 `RST_STREAM` with `INTERNAL_ERROR`) and the error is logged.

### Story 4: stack traces in TypeScript (P2)

As a developer, I want `error.stack` and the logs to show my `.ts` files, lines and columns, so that I can find the
failing line without a debugger.

Independent test: an error thrown three calls deep, through an `await` and a closure, prints four frames with the right
lines in development and release builds, with and without DWARF.

Acceptance scenarios:

1. Given a release build built with `--strip`, when an error is thrown and its `stack` is read, then the frames show
   `.ts` paths and lines from `.rt_lines` (D-024).

## Requirements

### Functional requirements

- **FR-001**: `throw` accepts only expressions whose type is `Error` or a subclass, or `unknown`; any other type is
  `strict::throw-non-error`. Unless the expression is a `new`, the value is checked when it is thrown, and throwing
  one that is no `Error` throws a `TypeError` with the code `ERR_BAD_CAST` in its place.
- **FR-002**: The binding of `catch (e)` has type `unknown`, as with `useUnknownInCatchVariables`, and its value is
  always an `Error` (FR-001); `catch` without a binding is accepted.
- **FR-003**: `try`, `catch` and `finally` follow ECMAScript completion semantics, including `return`, `break` and
  `continue` inside `finally`, and a `finally` that throws replacing the pending exception.
- **FR-004**: Exceptions propagate through `await`: a rejected promise awaited inside `try` enters `catch`; an exception
  in an `async` function rejects its promise.
- **FR-005**: The compiler emits unwind information (`.eh_frame` and a language-specific data area per function) and
  landing pads for `catch` and `finally`; the runtime provides the personality routine `rt_personality`, which uses
  the unwinder `libunwind.a` that the pinned Rust toolchain ships for its musl targets (D-048).
- **FR-006**: The non-throwing path of a function with `try` has no instructions added by the `try`. When a handler keeps
  values during calls of its own, as every `finally` with calls does with the error, the function saves the registers
  for them at its start and restores them at its end, once per call of the function.
- **FR-007**: `new Error(message, { cause })` and every subclass capture the return addresses of the call stack at
  construction by walking frame pointers (executables are built with frame pointers), up to `Error.stackTraceLimit`
  frames (default 32, a static field that can be set).
- **FR-008**: Reading `stack` resolves the addresses to TypeScript function names, files, lines and columns with
  `.rt_lines` and caches the string in the error; the format is `contracts/stack-format.md`.
- **FR-009**: Frames of the runtime and the standard library are omitted from `stack` unless `RT_BACKTRACE=full`; async
  frames show the awaiting functions in logical order, marked `async`.
- **FR-010**: The error classes `Error`, `TypeError`, `RangeError`, `SyntaxError`, `ReferenceError`, `URIError`,
  `EvalError`, `AggregateError` and `SuppressedError` exist with the members of `contracts/api-errors.md`, and user classes can extend
  them.
- **FR-011**: Every error the standard library or the runtime throws has a `code` string of the form `ERR_` followed by
  upper-case words, listed in `contracts/runtime-error-codes.md`; a code is never reused for another meaning.
- **FR-012**: An exception uncaught in an HTTP handler, middleware or loader produces a 500 response (if headers were
  not sent), a log entry with level `error`, the request's trace id, method, route and the stack; the core continues.
- **FR-013**: An exception uncaught in a server `task` or `stream` logs the same entry; a stream is closed with an error
  event (SSE `event: error`, WebSocket close code 1011).
- **FR-014**: An exception uncaught during module initialization or in `main` prints the error and stack to standard
  error and exits with code 1. The other cores run the same modules, so the process does not wait for them, and only the
  first error is printed.
- **FR-015**: A promise rejected with no handler by the end of the microtask checkpoint is logged once with level
  `error` and the stack; inside a request it also turns that request into a 500 if it has not answered yet (JD-010).
- **FR-016**: In development builds the 500 response body is an HTML or JSON page (by `Accept`) with the message and
  stack; in release builds the body is a problem document (RFC 9457) with the title `Internal Server Error` and no
  detail.
- **FR-017**: `Error.prototype.toString`, `name`, `message`, `cause`, `errors` (on `AggregateError`) and `code` follow
  ECMAScript and the contract.
- **FR-018**: Functions in a cycle of the call graph check the stack pointer against the core's stack limit in
  their entry and throw `RangeError` with code `ERR_STACK_OVERFLOW` when less than 64 KiB remain; any other overflow
  (native code, runtime) hits the guard page of the core's stack and aborts the process with a message naming the
  core and the last TypeScript frame.

### Success criteria

- **SC-001**: The exception corpus of 020 equals the reference engine on both targets and builds.
- **SC-002**: A loop of 10^8 calls inside `try` is within 1 % of the loop without `try`.
- **SC-003**: Throwing and catching one level up costs under 2 µs, stack capture included, on x86_64 at 3 GHz.
- **SC-004**: Under a load where 10 % of requests throw, the throughput of the others is within 5 % of a load with no
  errors, and no core stops.

## Edge cases

- An exception inside a `catch` while another is pending in `finally`: the newer exception wins, as in ECMAScript.
- The stack of core 0 is that of the main thread, which grows up to the limit of the process (`ulimit -s`); the limit is
  read when the core starts, and an unlimited stack counts as one of 8 MiB.
- An error thrown during unwinding of another (a destructor in `using`): `SuppressedError` semantics of TypeScript 5.2,
  with `error` and `suppressed`.
- `using` calls the method that the value had when it was declared, although a field with it changes later, and the end
  of a block with `await using` waits once for all the `null` and `undefined` that its variables hold. The head of a
  `for` can declare it, and the value is disposed of once, when the loop ends.
