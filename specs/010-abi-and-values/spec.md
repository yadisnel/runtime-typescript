# Specification 010: ABI and value representation

**Branch**: `010-abi-and-values` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M0 · **Source**: design
document sections 3.1 (how each construct compiles), 3.3, 5.2; decisions D-016, D-018, D-019.

## Summary

This specification fixes how every value of the language is laid out in memory and passed between functions, and the
set of runtime functions that generated code calls (`rt-abi`). Objects carry an 8-byte header the collector reads;
optional values of pointer types use null pointers and a reserved address for `undefined`; unions of primitives carry a
one-byte tag; arrays are a header with length and capacity and a separate buffer; closures are a code pointer with an
environment pointer. Generated functions follow the platform C calling convention (System V on x86_64, AAPCS64 on
arm64) so that runtime functions, FFI functions (060) and generated code call each other directly. The current core's
context is reached through an initial-exec thread-local variable, as in the engine.

## User stories

### Story 1: values laid out for speed (P1)

As a compiler developer, I want one documented layout per kind of value, so that both back ends, the collector and
the runtime agree byte for byte.

Independent test: a layout test per row of `contracts/layouts.md` that writes a value from generated code and reads it
from Rust, on both targets.

Acceptance scenarios:

1. Given `{ id: i64; name: string; active: boolean }`, when laid out, then the struct is header, `id` at 8, `name` at 16,
   `active` at 24, size 32, alignment 8.
2. Given `User | null`, when represented, then it is one pointer, null for `null`.

### Story 2: runtime functions with a stable contract (P1)

As a compiler developer, I want every function generated code may call listed with its signature, so that both back
ends emit the same calls and the runtime can change its implementation freely.

Independent test: the functions of `contracts/api-rt-abi.md` and of the contracts beside it, `api-rt-abi-text.md`,
`api-rt-abi-symbols.md`, `api-rt-abi-turns.md`, `api-rt-abi-decimal.md` and `api-weak-cells.md`, are the exported
symbols of `rt-abi`, checked by a test.

## Requirements

### Functional requirements

- **FR-001**: Every collected object starts with an 8-byte header: 32-bit type id (shape, class or built-in kind), 8
  bits of collector flags (mark, generation, pinned, immortal), 8 bits of region (heap, arena, read-only, stack) and 16 bits
  reserved for the collector.
- **FR-002**: Struct fields follow the shapes of 008 with natural alignment; booleans take 1 byte; fields are reordered
  only when the type is not observable by declaration order (never for classes, whose `Object.keys` order is
  declaration order); the order rule is fixed in `contracts/layouts.md`.
- **FR-003**: Optional and nullable pointer types use address 0 for `null` and address 8 for `undefined` (never a valid
  object address); `T | null | undefined` of a non-pointer type is a struct of a 1-byte tag and the value.
- **FR-004**: Unions with a discriminant field of literal type are laid out as one struct per member sharing the header;
  the type id tells the member. Each type of array and of promise has its own type id, which tells the members of
  `number[] | string[]`. Other unions (`string | i32`) are a 1-byte tag and a payload of the largest member,
  with each member over 16 bytes boxed.
- **FR-005**: Arrays are a header object with `length` (i64), `capacity` (i64) and a pointer to an element buffer;
  elements are stored unboxed by their element type; growth doubles capacity. What `RegExp.prototype.exec` gives is the
  same with one more pointer, to the object with its other properties, and all that reads an array reads it as one.
- **FR-006**: Strings follow 004. `Map` and `Set` of the language core follow the layout of 019 (insertion-ordered
  hash tables).
- **FR-007**: Closures are two words: code pointer and environment pointer (null for capture-free closures).
- **FR-008**: Objects of a class hold a vtable pointer after the header when any class of its inheritance tree has an
  overridden method; otherwise none. The rule covers the whole tree so that a field keeps its offset in the subclasses.
- **FR-009**: Promises are objects with state, value or reason, and a list of continuations; `promise <T>` stores `T`
  unboxed.
- **FR-010**: Generated functions use the platform C calling convention; each scalar of a parameter is an argument, and a
  result of more than two scalars goes through a buffer of the caller (012 `contracts/lowering.md`); the current core context is an initial-exec thread-local `RT_CORE` holding the heap, the current arena, the
  microtask queue and the preemption flag.
- **FR-011**: The functions of the contracts `contracts/api-rt-abi*.md` and `contracts/api-weak-cells.md` are the only
  entry points generated code uses; each is a C function, documented, and has a test. The ones that throw are written
  without a Rust frame, because a Rust frame of a release build, where a panic aborts, ends the process when an
  exception crosses it.
- **FR-012**: `bigint` values are a sign and a little-endian array of 64-bit limbs; values that fit in 62 bits are stored
  inline, tagged. A value has at most 2^20 bits; an operation past that throws `RangeError` `ERR_BIGINT_RANGE`.
- **FR-013**: `decimal` (022) is 128 bits: a 96-bit coefficient, a sign and a scale of 0 to 28, the layout of
  `contracts/layouts.md`.
- **FR-014**: The ABI version is a constant of `rt-abi`; packages are distributed as source and cached IR (018), never
  as machine code, so an ABI change only invalidates caches.

### Success criteria

- **SC-001**: Every layout test passes on both targets in development and release builds.
- **SC-002**: The symbol list test passes: no exported runtime function outside the contract and none missing.
- **SC-003**: A call from generated code to a runtime function costs no more than a C call (checked in generated code).

## Edge cases

- Recursive struct types (`type Node = { next: Node | null }`): always pointers.
- Empty object types: a header only, one shared immortal object per shape when frozen.
- Arrays of booleans: one byte per element.
