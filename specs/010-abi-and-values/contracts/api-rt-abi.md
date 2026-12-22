# Contract: runtime functions called by generated code

All are `extern "C"` symbols of `crates/rt-abi`. A `region` argument is 0 for the heap and 1 for the arena of the
request.

### `rt_alloc_heap`

```rust
extern "C" fn rt_alloc_heap(type_id: u32, size: u32) -> *mut u8;
```

Allocates in the core's heap; may run a collection (safepoint).

### `rt_alloc_arena`

```rust
extern "C" fn rt_alloc_arena(type_id: u32, size: u32) -> *mut u8;
```

Allocates in the current request arena, or in the heap when no arena is active.

### `rt_alloc_array`

```rust
extern "C" fn rt_alloc_array(elem_type: u32, elem_size: u32, capacity: i64, region: u8) -> *mut u8;
```

Allocates an array header and buffer.

### `rt_array_grow`

```rust
extern "C" fn rt_array_grow(array: *mut u8, min_capacity: i64);
```

Grows the buffer of an array.

### `rt_write_barrier`

```rust
extern "C" fn rt_write_barrier(object: *mut u8, field: *mut *mut u8, value: *mut u8);
```

Card marking for the generational collector and the development arena check.

### `rt_string_from_utf8`

```rust
extern "C" fn rt_string_from_utf8(ptr: *const u8, len: usize, region: u8) -> *mut u8;
```

Creates a string from bytes, validating UTF-8.

### `rt_string_concat`

```rust
extern "C" fn rt_string_concat(a: *mut u8, b: *mut u8, region: u8) -> *mut u8;
```

Concatenates two strings.

### `rt_string_compare`

```rust
extern "C" fn rt_string_compare(a: *mut u8, b: *mut u8) -> i32;
```

UTF-16 code-unit order (004).

### `rt_string_utf16_index`

```rust
extern "C" fn rt_string_utf16_index(s: *mut u8, index: i64) -> i64;
```

Byte offset of a UTF-16 index.

### `rt_number_to_string`

```rust
extern "C" fn rt_number_to_string(value: f64, radix: u32, region: u8) -> *mut u8;
```

ECMAScript number formatting.

### `rt_string_to_number`

```rust
extern "C" fn rt_string_to_number(s: *mut u8) -> f64;
```

ECMAScript number parsing.

### `rt_throw`

```rust
extern "C" fn rt_throw(error: *mut u8) -> !;
```

Starts unwinding with an error object.

### `rt_personality`

```rust
extern "C" fn rt_personality(version: i32, actions: i32, class: u64, exception: *mut u8, context: *mut u8) -> i32;
```

The personality routine (005).

### `rt_error_capture`

```rust
extern "C" fn rt_error_capture(error: *mut u8);
```

Records the stack of a new error.

### `rt_need_preempt`

```rust
extern "C" fn rt_need_preempt() -> bool;
```

The engine's preemption flag (002 FR-019). `rt-engine` defines the symbol and every rt program links it; `rt-abi` lists
it in the ABI without defining it again (D-057).

### `rt_preempt_yield`

```rust
extern "C" fn rt_preempt_yield();
```

Yields a synchronous task to the reactor (009).

### `rt_promise_new`

```rust
extern "C" fn rt_promise_new(type_id: u32) -> *mut u8;
```

Creates a pending promise.

### `rt_promise_resolve`

```rust
extern "C" fn rt_promise_resolve(promise: *mut u8, value: *const u8);
```

Resolves and schedules continuations as microtasks.

### `rt_promise_reject`

```rust
extern "C" fn rt_promise_reject(promise: *mut u8, error: *mut u8);
```

Rejects and schedules continuations.

### `rt_await`

```rust
extern "C" fn rt_await(state: *mut u8, promise: *mut u8, resume: extern "C" fn(*mut u8));
```

Registers a state machine continuation on a promise.

### `rt_microtask_enqueue`

```rust
extern "C" fn rt_microtask_enqueue(f: extern "C" fn(*mut u8), env: *mut u8);
```

Queues a microtask on the current core.

### `rt_checked_cast_fail`

```rust
extern "C" fn rt_checked_cast_fail(expected_type: u32, actual_type: u32) -> !;
```

Throws `TypeError` `ERR_BAD_CAST`.

### `rt_null_assertion_fail`

```rust
extern "C" fn rt_null_assertion_fail() -> !;
```

Throws `TypeError` `ERR_NULL_ASSERTION`.

### `rt_overflow_fail`

```rust
extern "C" fn rt_overflow_fail() -> !;
```

Throws `RangeError` `ERR_INT_OVERFLOW`.

### `rt_index_gap_fail`

```rust
extern "C" fn rt_index_gap_fail(index: i64, length: i64) -> !;
```

Throws `RangeError` `ERR_INDEX_GAP`.

### `rt_tdz_fail`

```rust
extern "C" fn rt_tdz_fail(name: *mut u8) -> !;
```

`name` is the string with the name of the binding.

Throws `ReferenceError` `ERR_TDZ`.

### `rt_arena_violation`

```rust
extern "C" fn rt_arena_violation(object_site: u32, value_site: u32) -> !;
```

Development-build abort of 008 FR-006.
