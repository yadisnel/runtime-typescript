# Contract: runtime functions called by generated code

All are C symbols of `crates/rt-abi`, called with the C convention of the platform. The ones declared
`extern "C-unwind"` can throw: an exception leaves them as it leaves a compiled function (005). The others never do.

A `region` is 0 for the heap and 1 for the current arena; without an arena, 1 is the heap too. A pointer parameter is a
live object of the kind the text names. When a function that allocates finds no memory after a full collection, it throws
`RangeError` `ERR_OUT_OF_MEMORY` in a request and ends the process with code 137 outside one (011 FR-012).

Before the first call on a core the runtime makes its heap (`Heap::init_core`) and calls `rt_abi::start_core`.

### `rt_alloc_heap`

```rust
extern "C-unwind" fn rt_alloc_heap(type_id: u32, size: u32) -> *mut u8;
```

Allocates in the core's heap; may run a collection (safepoint).

### `rt_alloc_arena`

```rust
extern "C-unwind" fn rt_alloc_arena(type_id: u32, size: u32) -> *mut u8;
```

Allocates in the current request arena, or in the heap when no arena is active.

### `rt_alloc_array`

```rust
extern "C-unwind" fn rt_alloc_array(elem_type: u32, elem_size: u32, capacity: i64, region: u8) -> *mut u8;
```

Allocates an empty array with room for `capacity` elements. `elem_type` is the type id whose pointer map describes one
element (`contracts/layouts.md`). With a capacity of 0 there is no buffer.

### `rt_array_grow`

```rust
extern "C-unwind" fn rt_array_grow(array: *mut u8, elem_type: u32, elem_size: u32, min_capacity: i64);
```

Gives an array a buffer for `min_capacity` elements or more, at least double the one it has, and copies the elements in
use. An array that has the room stays as it is.

### `rt_write_barrier`

```rust
extern "C" fn rt_write_barrier(object: *mut u8, field: *mut *mut u8, value: *mut u8);
```

Runs before `value` is stored at `field` of `object`, in every build; it does not store it. For an element, `object` is the
array and `field` the slot in its buffer. It marks the card of an old object that gets a young one, tells an incremental
mark what was stored, and ends the process when an arena pointer would enter the heap (011 FR-016). The stores that fill a
new object need no barrier until the next call of this contract that can allocate.

### `rt_string_from_utf8`

```rust
extern "C-unwind" fn rt_string_from_utf8(ptr: *const u8, len: usize, region: u8) -> *mut u8;
```

Creates a string from bytes. Bytes that are not UTF-8 throw `TypeError` `ERR_ENCODING_INVALID_DATA`.

### `rt_string_concat`

```rust
extern "C-unwind" fn rt_string_concat(a: *mut u8, b: *mut u8, region: u8) -> *mut u8;
```

Concatenates two strings; past the longest string it throws `RangeError` `ERR_STRING_TOO_LONG`. With an empty operand it
gives the other one when that one lives long enough for `region`.

### `rt_string_compare`

```rust
extern "C" fn rt_string_compare(a: *mut u8, b: *mut u8) -> i32;
```

UTF-16 code-unit order (004): −1, 0 or 1.

### `rt_string_utf16_index`

```rust
extern "C" fn rt_string_utf16_index(s: *mut u8, index: i64) -> i64;
```

Byte offset of the code point that holds the UTF-16 unit at `index`, the byte length for the end of the string, and −1
outside it. It may build the string's index, in the heap.

### `rt_number_to_string`

```rust
extern "C-unwind" fn rt_number_to_string(value: f64, radix: u32, region: u8) -> *mut u8;
```

ECMAScript number formatting. A radix outside 2 to 36 throws `RangeError` `ERR_RADIX`.

### `rt_string_to_number`

```rust
extern "C" fn rt_string_to_number(s: *mut u8) -> f64;
```

ECMAScript number parsing.

### `rt_bigint_binary`

```rust
extern "C-unwind" fn rt_bigint_binary(op: u32, a: u64, b: u64, region: u8) -> u64;
```

`a op b` on `bigint` values. The operators are, from 0: `+`, `-`, `*`, `/`, `%`, `**`, `&`, `|`, `^`, `<<` and `>>`.
Dividing by zero throws `RangeError` `ERR_DIV_ZERO`; a result over 2^20 bits or a negative exponent, `RangeError`
`ERR_BIGINT_RANGE`.

### `rt_bigint_unary`

```rust
extern "C-unwind" fn rt_bigint_unary(op: u32, bits: u64, a: u64, region: u8) -> u64;
```

`-a` (0), `~a` (1), `BigInt.asIntN(bits, a)` (2) and `BigInt.asUintN(bits, a)` (3).

### `rt_bigint_compare`

```rust
extern "C" fn rt_bigint_compare(a: u64, b: u64) -> i32;
```

The order of two `bigint` values: −1, 0 or 1.

### `rt_bigint_to_string`

```rust
extern "C-unwind" fn rt_bigint_to_string(a: u64, radix: u32, region: u8) -> *mut u8;
```

`a.toString(radix)`. A radix outside 2 to 36 throws `RangeError` `ERR_RADIX`.

### `rt_throw`

```rust
extern "C-unwind" fn rt_throw(error: *mut u8) -> !;
```

Starts unwinding with an error object. Without a frame that catches it, the process ends with code 1.

### `rt_catch`

```rust
extern "C" fn rt_catch(exception: *mut u8) -> *mut u8;
```

The first call of the landing pad of a `catch`: takes the exception the unwinder passed in the first register, ends its
flight and gives the error. A `finally` that goes on unwinding calls `_Unwind_Resume` with the exception instead.

### `rt_personality`

```rust
extern "C" fn rt_personality(version: i32, actions: i32, class: u64, exception: *mut u8, context: *mut u8) -> i32;
```

The personality routine (005). It reads the tables of the function in the format of GCC and LLVM, with landing pads
relative to the start of the function. An action with a type is a `catch`, which takes every rt exception and no foreign
one; an action without a type, or no action, is a `finally`. The landing pad gets the exception in the first register and 1
for a `catch` or 0 for a `finally` in the second.

### `rt_error_capture`

```rust
extern "C" fn rt_error_capture(error: *mut u8);
```

Records the return addresses of the calls under way in a new error, up to 32, by walking the frame pointers (005 FR-007).

### `rt_need_preempt`

```rust
extern "C" fn rt_need_preempt() -> bool;
```

The engine's preemption flag (002 FR-019). `rt-engine` defines the symbol and every rt program links it; `rt-abi` lists
it in the ABI without defining it again (D-057).

### `rt_preempt_yield`

```rust
extern "C-unwind" fn rt_preempt_yield();
```

Yields a synchronous task to the reactor (009).

### `rt_promise_new`

```rust
extern "C-unwind" fn rt_promise_new(type_id: u32, region: u8) -> *mut u8;
```

Creates a pending promise of a registered type, in the region the escape analysis chose (008).

### `rt_promise_resolve`

```rust
extern "C" fn rt_promise_resolve(promise: *mut u8, value: *const u8);
```

Fulfills the promise with the value at `value` and queues its continuations as microtasks, in the order they were
registered. A promise that is settled stays as it is.

### `rt_promise_reject`

```rust
extern "C" fn rt_promise_reject(promise: *mut u8, error: *mut u8);
```

Rejects the promise and queues its continuations in the same way.

### `rt_await`

```rust
extern "C-unwind" fn rt_await(state: *mut u8, promise: *mut u8, resume: extern "C-unwind" fn(*mut u8));
```

Runs `resume(state)` in a microtask once the promise is settled, also when it is already. A state in an arena cannot wait
on a promise of the heap, which can outlive it.

### `rt_microtask_enqueue`

```rust
extern "C" fn rt_microtask_enqueue(f: extern "C-unwind" fn(*mut u8), env: *mut u8);
```

Queues `f(env)` on the current core.

### `rt_checked_cast_fail`

```rust
extern "C-unwind" fn rt_checked_cast_fail(expected_type: u32, actual_type: u32) -> !;
```

Throws `TypeError` `ERR_BAD_CAST`.

### `rt_null_assertion_fail`

```rust
extern "C-unwind" fn rt_null_assertion_fail() -> !;
```

Throws `TypeError` `ERR_NULL_ASSERTION`.

### `rt_overflow_fail`

```rust
extern "C-unwind" fn rt_overflow_fail() -> !;
```

Throws `RangeError` `ERR_INT_OVERFLOW`.

### `rt_index_gap_fail`

```rust
extern "C-unwind" fn rt_index_gap_fail(index: i64, length: i64) -> !;
```

Throws `RangeError` `ERR_INDEX_GAP`.

### `rt_tdz_fail`

```rust
extern "C-unwind" fn rt_tdz_fail(name: *const u8) -> !;
```

Throws `ReferenceError` `ERR_TDZ`; `name` is a string with the name of the binding.

### `rt_arena_violation`

```rust
extern "C" fn rt_arena_violation(object_type: u32, value_type: u32) -> !;
```

Ends the process with code 134 and the types of the heap object and of the arena object (008 FR-006, 011 FR-016).
