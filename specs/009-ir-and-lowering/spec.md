# Specification 009: IR and lowering

**Branch**: `009-ir-and-lowering` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M0 · **Source**: design
document sections 4.1 (typed IR), 5.3 and figure 2; decisions D-019, D-028.

## Summary

rt has its own typed intermediate representation, the point where the server and the client meet: the same IR feeds
Cranelift (012), LLVM (052) and the island JavaScript emitter (043). Lowering turns the annotated typed IR into it:
`async` functions and generators become stackless state machines that the reactor advances, closures become structs of
captures with a function pointer, exceptions become explicit unwind edges, destructuring and spread become simple
operations, and the code gets the safepoints the collector and the preemption of the reactor need. This specification
defines the IR, its verifier, its text format for tests, and every lowering rule.

## User stories

### Story 1: one IR for every back end (P1)

As a compiler developer, I want one typed IR with a verifier and a text format, so that each back end and each lowering
can be tested in isolation.

Independent test: every lowering test is an input program and an expected IR text; the verifier accepts every IR the
lowering produces and rejects a corpus of malformed IR.

Acceptance scenarios:

1. Given a lowered function, when printed and parsed back, then the result is identical.
2. Given an IR block that uses a value before its definition, when verified, then the verifier names the block and the
   value.

### Story 2: async without stacks (P1)

As someone who runs an rt server, I want thousands of in-flight requests to cost a few kilobytes each, so that slow
clients do not exhaust memory.

Independent test: 50,000 requests each awaiting a 10 s timer; resident memory grows by under 2 KiB per request beyond
the connection buffers.

Acceptance scenarios:

1. Given an `async` function with three `await` points, when lowered, then it becomes a state struct holding only the
   locals live across awaits, and a `resume` function with one state per await.
2. Given an `await` on an already resolved promise, when executed, then the continuation runs at the next microtask
   checkpoint, as in JavaScript.

### Story 3: loops that yield (P1)

As someone who runs an rt server, I want a long loop in one request not to starve the other requests of the core.

Independent test: a request that loops 10^9 times without `await` and concurrent short requests; the short requests'
p99 stays under 2 ms.

Acceptance scenarios:

1. Given a loop without calls, when lowered, then its back edge polls `rt_need_preempt` and, when it is set, the
   function yields to the reactor through a preemption point.

## Requirements

### Functional requirements

- **FR-001**: The IR is in SSA form with typed values, basic blocks with parameters, explicit unwind edges on calls that
  can throw, and the types of `contracts/ir-types.md`; it is defined in `crates/rtc-ir`.
- **FR-002**: The IR has a text format (one function per block of text) with a printer and a parser that round-trip,
  used by every lowering test.
- **FR-003**: The IR verifier checks dominance, types of operands, block parameter counts, terminators, unwind edges,
  safepoint placement and region annotations; every pass runs it in development builds of the compiler.
- **FR-004**: Every `async` function that waits lowers to a state struct, a function that allocates it and returns the
  promise, and a `resume(state)` function that runs up to the next wait and is called again by the promise it waits
  for. The struct holds only values live across suspension points. The struct and the promise each go in the region
  chosen by 008. An `async` function that never waits is one function without a state struct.
- **FR-005**: Promise semantics follow ECMAScript: `await` always continues in a later microtask, in the arena of the
  function that waits, and never when that arena has ended; microtasks of a core run before the next reactor task; `Promise.prototype.then` callbacks run in registration order.
- **FR-006**: Generators and async generators lower to state machines with `next`, `return` and `throw` entry points
  following ECMAScript's generator semantics, including `finally` on early `return`.
- **FR-007**: `for…of` over arrays, strings, `Map`, `Set` and `rt:collections` types lowers to index or cursor loops
  without iterator objects; over other iterables it uses the iterator protocol. `[Symbol.iterator]()` written in the
  program gives an iterator object of `std/lang/iterator.ts` for an array, a tuple or a string, also when the value is
  held as an `Iterable`.
- **FR-008**: Closures lower to a struct of captured values (by reference cell when a captured variable is assigned
  after capture, by value otherwise) and a code pointer; a closure that captures nothing is a plain function pointer.
  The declaration of a variable counts as an assignment. When a closure exists before it runs, the cell records whether
  it ran and a read through the closure checks it (`ERR_TDZ`). Each iteration of a `for` has its own cell.
- **FR-009**: Classes lower to a struct, a constructor function and, for overridden methods, a vtable per class with
  slots in declaration order; `super` calls are direct.
- **FR-010**: Destructuring, spread, rest, default parameters, optional chaining, `??`, logical assignment, template
  literals and tagged templates lower to simple operations; tagged templates pass a frozen strings array created once.
  An object where a primitive is asked for gives what its `[Symbol.toPrimitive]` returns for `"string"` in a template,
  `"number"` in an order or an arithmetic operator and `"default"` in a sum; without that member, its `toString` in a
  template and in the sum of a `Date`, and its `valueOf` in any other place, or its `toString` when `valueOf` returns
  an object.
- **FR-011**: `try`, `catch`, `finally` and `using` lower to landing pads and cleanup blocks (005).
- **FR-012**: Every loop back edge gets a preemption point, and so does the entry of every function that can be called
  again before it returns, where a call of a closure or of a method counts as a call of any function they can name. A
  function that neither loops nor recurs ends by itself and has none. A preemption point polls `rt_need_preempt` (002)
  and yields when it is set. Compiled code runs in turns, each on a stack of its own of 1 MiB (D-080): the call of a
  handler, or the microtasks that follow a task, also those of `async` functions. A turn that yields is parked with its
  stack, its arena, its trace context and its queue of microtasks, and the core serves other requests until it goes on.
  Each turn is of a request, or of the core. A microtask is of the request whose code asked for it, wherever its state is.
  While a turn of a request is parked, no other code of that request runs: its microtasks wait in the queue of the parked
  turn, and its next turns wait for that one to end. A core parks up to 32 turns. With 32 parked, a turn that is asked to
  yield goes on without yielding.
- **FR-013**: Safepoints for the collector are the calls into the runtime that may allocate and the preemption points;
  between safepoints, generated code holds heap pointers in registers freely. The collector scans conservatively the
  stack in use and those of the parked turns, with the registers each one had when it yielded (011 FR-004).
- **FR-014**: Allocation sites lower to `alloc_stack`, `alloc_arena` or `alloc_heap` according to 008, with the arena check of 008 FR-006 on heap stores in every build.
- **FR-015**: Module initialization lowers to one function per module run once per core in post-order. A binding has a
  temporal dead zone flag only when something may read it before its declaration runs: a function or another module reads
  it, and the module is in an import cycle, or runs a call or waits before the end of the declaration. The function of
  a module whose top level waits gives a promise. When a module of the program waits, the function `rt:start#@init`
  runs the modules one after another and waits for each, and the program starts when its promise is resolved.
- **FR-016**: The IR keeps the source span of every instruction for `.rt_lines` and DWARF (017).
- **FR-017**: The island JavaScript emitter (043) reads the same IR for client functions; operations with no JavaScript
  equivalent (native integers) carry their JavaScript lowering in the IR (`i64` as `number` within ±2^53 checked, or
  `bigint` when a value can exceed it).
- **FR-018**: A function, a method or a constructor with overloads lowers to two functions: the implementation, with its
  own signature, and the one its name stands for, whose signature answers for all of its overloads. The second one
  converts the arguments and the result. What the implementation returns is checked against the overload that the
  checker chose for the call, and a value of another type throws `ERR_BAD_CAST` (JD-050). The type parameters that only
  the implementation has take the types that make its signature the one of that overload: `wrap(v: string): string[]`
  implemented by `wrap<T>(v: T): T[]` runs with `T` as `string`. A parameter tells a type before the result does.
- **FR-019**: An object of the program with a `then` that can be called is taken for a promise where ECMAScript does it:
  in `await`, in the `return` of an `async` function, in what settles a promise and in what the members of `Promise`
  take, also when the object is held as an `unknown`. A promise of `std/lang/promise.ts` stands for the object: a
  microtask calls its `then`, only the first call of the two functions it gets counts, and an error it throws rejects
  the promise. What waits for the object goes on in the same microtask as in ECMAScript. Holding the object as a
  `PromiseLike<T>` makes that promise (JD-051).
- **FR-020**: A function or a method called through a type whose rest parameter is at another place, or that only one of
  the two has, gets each argument where JavaScript passes it: those that it names come out of the array of the call, and
  those that its rest parameter takes go into its array. The type of a closure says whether its last parameter is a rest
  one. An argument that the function does not take throws `ERR_BAD_CAST` (JD-036).

### Success criteria

- **SC-001**: Every lowering rule has an input program and an expected IR text; all pass and round-trip.
- **SC-002**: State structs of the `fullstack` example's handlers are under 512 bytes; memory per awaiting request
  under 2 KiB beyond connection buffers.
- **SC-003**: The p99 of short requests under a concurrent 10^9-iteration loop stays under 2 ms.
- **SC-004**: The verifier rejects every program of the malformed IR corpus with the expected message.

## Edge cases

- `await` inside `finally`: allowed; the state machine keeps the pending completion across the await.
- A generator abandoned without `return`: its state struct is collected; `finally` blocks do not run, as in
  JavaScript.
- Deep recursion of `async` functions: each call allocates its state; there is no native stack growth.
