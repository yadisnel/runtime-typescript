# Contract: layouts

| Kind | Layout | Size and alignment |
| --- | --- | --- |
| `boolean` | 1 byte, 0 or 1 | 1, 1 |
| `i32`, `u32`, `f32` | native | 4, 4 |
| `i64`, `u64`, `f64`, `number` | native | 8, 8 |
| `u8` | native | 1, 1 |
| 16-bit integer of the IR | native | 2, 2 |
| Pointer types (objects, strings, arrays, closures' environment) | address; 0 `null`, 8 `undefined` | 8, 8 |
| `T \| null \| undefined` of a type that is not a pointer type | tag u8 (0 value, 1 null, 2 undefined), then the value at the alignment of T | size of T + alignment of T, align of T |
| Union of pointer types, with or without `null` and `undefined` | address, as a pointer type; the header of the object tells the member, and an object of no other member is of the `ptr` or the `Iterable` | 8, 8 |
| General union | tag u8 (see below), payload at byte 8 as large as the largest member; a member over 16 bytes is a pointer to a box; a `decimal` payload is only 8-aligned | 16 or 24, 8 |
| Object and class | header (8), vtable pointer if needed (8), then for each class of the chain, superclass first: the presence bits of its fields and the fields | a multiple of its alignment, 8 (16 with a `decimal` field) |
| Array | header (8), length i64, capacity i64, pointer to the first element (null while the capacity is 0) | 32, 8 |
| Match of a pattern | the four fields of an array, then a pointer to the object with `index`, `input`, `groups` and `indices` | 40, 8 |
| Element buffer | header (8), element type id u32, element size u32, elements from byte 16 | 16 + capacity × element size, 16 |
| Closure | code pointer, environment pointer | 16, 8 |
| `bigint` | `v × 4 + 1` for a value `v` of 62 bits, else a pointer to its limbs | 8, 8 |
| `symbol` | header (8), pointer to the string that describes it, or `undefined` | 16, 8 |
| Limbs of a `bigint` | header (8), negative u32 (0 or 1), count u32, `count` u64 of the magnitude, least significant first | 16 + 8 × count, 8 |
| Vtable | class type id u32, 4 bytes of padding, superclass vtable or null, one code pointer per slot in declaration order | 16 + 8 × slots, 8 |
| `promise <T>` | header (8), state u32 (0 pending, 1 fulfilled, 2 rejected), flags u32 (bit 0: handled; bit 1: it stands for an object with a `then`), last continuation, reason of the rejection or, while it is pending with bit 1, the list of what follows it, value from byte 32 | 32 + size of T, 8 or 16 |
| Error | header (8), vtable pointer (always there; null while the program overrides nothing), the byte of the presence bit of `cause`, `name` at byte 24, `message`, `cause` as an `unknown`, `code`, trace or null; then `errors` in `AggregateError`, `error` and `suppressed` in `SuppressedError` | 80, 88 or 96, 8 |
| Trace of an error | header (8), count i64, `count` return addresses, the innermost first | 16 + 8 × count, 8 |
| Continuation | header (8), resume function, state struct or null, continuation registered before it or null, name of the arena of the state (0: none), state struct when it is in an arena and the continuation in the heap, number of the request whose code waits (0: the core), number that the program gave that code (0: none), return address of the call with which an `async` function waits, whose state struct starts with an i32 and, at byte 16, its promise (0: a function of the runtime) | 72, 8 |
| Dynamic object, of any keys | header (8), array of strings with the keys, array of `unknown` with their values, table of places or null while it has 8 keys or fewer | 32, 8 |
| Table of places | header (8), number of slots u32, a power of two, 4 bytes of padding, then a u32 per slot: 0, or the place of a key plus one | 16 + 4 × slots, 8 |
| String | the fields of `contracts/string-representation.md`, bytes from byte 32 | 32 + byte length, 8 |
| Weak cell | header (8), target, value, notice; the target and the value are null once the target died, and the notice is an object whose first field is a closure, or null | 32, 8 |
| `decimal` | from the least significant bit: coefficient 96 bits, sign 1 bit, scale 5 bits, 26 bits zero; zero has no sign | 16, 16 |

The tag of a general union numbers the ways its members are held, without repeats, in this order: `boolean`, `u8`, 16-bit
integer, `i32`, `u32`, `f32`, `i64`, `u64`, `f64`, pointer types, `bigint`, `decimal`, closures. `null` and `undefined` are
held as a pointer type. Two members held as pointers have the same tag, and the header of the object tells them apart. So
`string | number` and `string | Point | number` are the same bytes, and the analysis can give one shape to objects with fields of
both types.

An `unknown` is the general union of `boolean`, `i64`, `u64`, `f64`, the pointer types, `bigint` and the closures,
whose tags go from 0 to 6 in that order. A number is held as one of three of them:

- A `number`, an `f32` and an integer of up to 32 bits are an `f64`. So is an `i64` or a `u64` from -2^53 to 2^53.
- Another `i64` is an `i64`, and so is another `u64` that an `i64` has room for. The rest of the `u64` are a `u64`.

`typeof` gives `"number"` for the three. `===`, `Object.is` and the keys of `Map` and `Set` compare them by their
exact values, and `String`, `JSON.stringify` and `console.log` write all the digits (JD-001). An `unknown` narrowed to
`number` gives the nearest `number`. A type guard of a native type takes any number that the type has. So does a list of
a native type that is seen as an `unknown[]`, which throws `ERR_BAD_CAST` when another one is written.

## Fields

Field order rule: declaration order; for classes, superclass fields first. Padding is never reordered away for classes;
for anonymous object types the shape keeps declaration order as well, so `JSON.stringify` and `Object.keys` follow it.

- Each field starts at the next multiple of its alignment after the end of the field before it. The first field of a
  subclass follows the last field of its superclass, inside the superclass's trailing padding when it fits.
- An optional field has a presence bit, unless its type is a pointer type without `undefined`: that field is absent when
  it holds `undefined`. The bits of the fields a class declares are in whole bytes right before its first field, in
  declaration order from bit 0 of the first byte up.
- Every class of an inheritance tree has the vtable pointer when any class of the tree has an overridden method, so that
  the fields of a class have the same offsets in its subclasses.
- Every object starts at a multiple of 16.

The implementations are `ObjectLayout` in `crates/rt-abi/src/layouts.rs` and `Layout` in
`crates/rtc-analysis/src/layout.rs`; `crates/rtc-analysis/tests/layout.rs` compares them.

## Bytes of an `ArrayBuffer`

An `ArrayBuffer` is an object of a class of `std/lang` that points to an array of `u8`. The length of that
array is the `byteLength` of the buffer and its capacity is at least the `maxByteLength`; the bytes past the length are
zero. A typed array and a `DataView` point to the same array of `u8`, so they see each change of its length. When the
buffer gives its bytes to another one, the array keeps no buffer and its length is 0.

The elements of a typed array have their native width, with the least significant byte first, from a place that is a
multiple of that width. The buffer starts at a multiple of 16, so each element is aligned.

| Number | Class | Element |
| --- | --- | --- |
| 0, 1, 2 | `Int8Array`, `Uint8Array`, `Uint8ClampedArray` | 1 byte |
| 3, 4 | `Int16Array`, `Uint16Array` | 2 bytes |
| 5, 6 | `Int32Array`, `Uint32Array` | 4 bytes |
| 7, 8, 9 | `Float16Array`, `Float32Array`, `Float64Array` | binary16, binary32 and binary64 of IEEE 754 |
| 10, 11 | `BigInt64Array`, `BigUint64Array` | 8 bytes, the low 64 bits of the `bigint` |

## Built-in type ids

| Id | Kind |
| --- | --- |
| 0 | free cell of the heap |
| 1 | bytes without pointers; as an element type, elements without pointers |
| 2 | string |
| 3 | array of strings, and append buffer |
| 4 | element buffer |
| 5 | limbs of a `bigint` |
| 6 | continuation |
| 7 | element type: one pointer or `bigint` |
| 8 | element type: closure |
| 9, 10 | element types: general union of 16 and of 24 bytes |
| 11 | dynamic object |
| 12 | symbol |
| 13 | weak cell |
| 14 | match of a pattern, which is a list for all that reads one |
| 16 to 24 | `Error`, `TypeError`, `RangeError`, `SyntaxError`, `ReferenceError`, `URIError`, `EvalError`, `AggregateError`, `SuppressedError` |
| 256 and up | the types of the program: its shapes, and each type of array and of promise |

The error classes that a program compiles have ids of the program as well. A test of whether an object is of one of them
accepts both ids, and for `Error` every id from 16 to 24.
