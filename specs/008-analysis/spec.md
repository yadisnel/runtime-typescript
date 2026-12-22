# Specification 008: Analysis

**Branch**: `008-analysis` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M0 (reachability, shapes, escape analysis for arenas), M1 (the rest) · **Source**: design
document section 4.1 (analysis) and section 5.2; decisions D-016, D-019.

## Summary

The analysis phase computes what makes the code fast, on the typed IR of 007 for the whole program: the fixed shape and
layout of every object type, integer inference for `number` variables (004), escape analysis that decides whether each
allocation can live in the request arena or must go to the core's heap, devirtualization of method calls whose receiver
class is known, monomorphization of every generic reachable from the entry points, inlining decisions, dead code
elimination and the purity facts `comptime` and static pages need. Every decision is sound: when the analysis cannot
prove a fact it takes the safe choice (heap allocation, virtual call, `f64`). Its results annotate the IR that 009
lowers.

## User stories

### Story 1: request data lives in the arena (P1)

As someone who runs an rt server, I want the values that do not outlive a request (the parsed request, intermediate
results, the HTML being written) allocated in the request arena, so that the collector has almost nothing to do.

Independent test: the `rest-api` example under load; the metric `rt_heap_allocations_per_request` stays under 5 and
`rt_arena_bytes_per_request` holds the rest.

Acceptance scenarios:

1. Given a handler that builds an array, maps it and returns `Response.json(result)`, when analysed, then every
   allocation of the handler is marked `arena`.
2. Given a handler that stores an object into a module-level cache, when analysed, then that object and everything it
   references at the store point is marked `heap`.
3. Given a value whose escape cannot be proven either way (passed to an unknown closure stored elsewhere), then it is
   marked `heap`.

### Story 2: generic code as fast as specialized code (P1)

As a library author, I want generic functions and classes specialized per type, so that `HashMap<string, i64>` is as
fast as a hand-written map of strings to integers.

Independent test: a benchmark of `HashMap<string, i64>` against a hand-specialized version; within 2 %.

Acceptance scenarios:

1. Given `HashMap<string, i64>` and `HashMap<i32, User>` used in a program, when analysed, then two instantiations
   exist with separate layouts and code, and no boxing of `i64` or `i32`.

### Story 3: calls that need no vtable (P2)

As a developer, I want method calls on a known class to be direct calls the compiler can inline.

Independent test: a call on a `final`-in-practice class (no subclass in the program) compiles to a direct call.

Acceptance scenarios:

1. Given an abstract class with one concrete subclass in the whole program, when a method is called through the
   abstract type, then the call is direct.

## Requirements

### Functional requirements

- **FR-001**: Every object type, class and tuple gets a shape: fields in declaration order (class fields after their
  superclass fields), each with an offset and alignment per 010, a presence bitmap for optional fields, and a shape id
  shared by structurally identical object types.
- **FR-002**: Integer inference implements FR-008 of 004: a `number` variable becomes `i64` only with a proof of integer
  values within ±(2^53 − 1) and never `-0`, `NaN` or a fraction; the proof uses induction variables, `length` bounds,
  integer-typed sources and range propagation.
- **FR-003**: Escape analysis classifies every allocation site as `stack` (does not outlive its function, has a
  fixed size and is held only by variables and arguments), `arena` (does not outlive the request or task of its core) or `heap`, interprocedurally on the whole
  program, with function summaries for recursion and for calls through closures and vtables.
- **FR-004**: A value escapes to the heap when it is stored into a module-level binding, into a heap object, into a
  value of `rt:core` local storage, into a cache, a timer callback, a server `task`, a stream or a promise that outlives
  the request, or when it is passed to a native function not annotated as non-capturing.
- **FR-005**: An `arena` allocation inside a request becomes a `heap` allocation when the same code runs where there is
  no arena (module initialization, timers, a task nothing waits for); a server task has its own arena (011 FR-008).
  The analysis emits both versions or a runtime branch on the current
  arena, chosen by a cost rule in `contracts/escape-rules.md`.
- **FR-006**: In every build (011 keeps it in release builds) every store of a pointer into a heap object checks that the stored value does not
  point into an arena; a violation aborts with `rt: arena pointer stored in heap` and the types of both objects (D-062), so a defect of the analysis
  becomes a crash with its cause and never a use-after-free.
- **FR-007**: Monomorphization creates one instantiation per distinct list of concrete type arguments reachable from the
  entry points, up to depth 64 (003); instantiations that produce identical machine-level layouts and code (for
  example, two reference types handled only by pointer) are merged.
- **FR-008**: Devirtualization turns a virtual call into a direct call when the receiver's class is known by type or by
  flow, or when the declared class has one implementation of the method in the whole program.
- **FR-009**: Inlining inlines functions under 40 IR instructions, closures passed to a known higher-order callee
  (`map`, `filter`, `forEach`, `reduce` of the language core and `rt:collections`), and every function called once; the
  limits are in `contracts/inlining.md`.
- **FR-010**: Dead code elimination removes functions, methods, classes, module bindings and string literals not
  reachable from the entry points, after devirtualization.
- **FR-011**: The purity analysis marks functions with no side effects outside their arguments and return value, and
  functions whose result depends only on their arguments and compile-time constants, for `comptime` (015) and static
  pages (043).
- **FR-012**: The loop-concatenation pattern of 004 FR-016 is detected and marked for the append-buffer lowering.
- **FR-013**: The analysis is deterministic: the same program and options produce the same annotations and the same
  executable byte for byte.
- **FR-014**: `rt build --explain <file>:<line>` prints, for the allocations and calls on that line, the decision taken
  (arena, heap, stack; direct, virtual; inlined or not) and the reason; the option is wired in 040.

### Success criteria

- **SC-001**: On the `rest-api` and `fullstack` examples, at least 95 % of bytes allocated while serving a request are
  arena or stack bytes.
- **SC-002**: Specialized `HashMap<string, i64>` within 2 % of a hand-specialized map.
- **SC-003**: Zero arena-escape aborts (FR-006) across the whole test suite in development builds, and the soundness
  corpus (programs designed to escape in every listed way) is classified `heap` at every escaping site.
- **SC-004**: Analysis of `examples/modules-200` under 200 ms on 8 host cores.

## Edge cases

- A closure created in a request and registered as a timer callback: `heap`, with its captures.
- An exception object thrown out of a request handler and logged: `heap` only when the logger keeps it (the log buffer
  copies the formatted text, so the error stays `arena`).
- Generic recursion over an ever-growing type: stopped at depth 64 with `strict::generic-depth`.
