# Research: 003 Strict language

## R1. Numeric aliases

- Decision: `type i64 = number` for the official compiler (D-016).
- Reason: branded types (`number & { __brand }`) make `let x: i64 = 0` an error in the official compiler, which breaks
  the example of section 3.2 and principle I.
- Alternatives: brands with optional properties (rejected by weak-type detection); `bigint` for 64-bit types (breaks
  `let x: i64 = 0` and mixes `bigint` and `number` arithmetic).

## R2. Module state per core

- Decision: module bindings are per core, immutable ones shared (FR-016).
- Reason: shared mutable module state would need locks or break principle II; per-core state keeps the JavaScript
  model of a single-threaded module inside each core.

## R3. Decorators

- Decision: standard decorators applied statically once per core.
- Reason: the design document allows decorators "evaluable at compile time". A standard decorator receives the method
  and a context object whose fields are compile-time constants; applying it at module initialization keeps the
  semantics of TypeScript 5 decorators and needs no dynamic code.

## R4. `JSON.parse` returning `unknown`

- Decision: a tagged JSON value with narrowing support (FR-015).
- Reason: existing TypeScript code parses JSON and narrows it; rejecting `JSON.parse` would push every such program to
  `rt:json`. `json.parse<T>` (026) stays the fast path.
