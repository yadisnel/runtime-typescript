# Research: 009 IR and lowering

## R1. State machines like Rust futures

- Decision: one state struct per `async` function with only cross-await live values, as Rust's generator transform
  does.
- Reason: section 5.3 asks for stackless async; Rust shows the layout is compact and fast.

## R2. Preemption of synchronous code

- Decision: back-edge polls plus stack switching through the engine's `thread` facility for all compiled code, in turns
  that belong to a request (D-080).
- Reason: Seastar's model is cooperative; rt cannot trust user loops to yield, and section 7.6 needs timeouts to cancel
  long requests. A turn that yields keeps the microtasks of its request, so none runs between two of its statements.

## R3. Block parameters instead of phi nodes

- Decision: blocks with parameters, as Cranelift.
- Reason: maps one-to-one to Cranelift.
