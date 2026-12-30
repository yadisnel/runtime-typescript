# Contract: runtime functions of `rt:core`

The entry points that `std/core/` calls (030 FR-002). The conventions and the errors of memory are those of
[the other runtime functions](api-rt-abi.md).

A core sends a list of functions, which goes as a copy of the list and of everything it reaches: of a function, its code and
what it captured. The objects of read-only memory are shared. What comes to a core waits there in the order it came.

### `rt_core_id`

```rust
extern "C" fn rt_core_id() -> i32;
```

The number of the current core.

### `rt_core_count`

```rust
extern "C" fn rt_core_count() -> i32;
```

How many cores the process has.

### `rt_core_kind`

```rust
extern "C" fn rt_core_kind(list: *mut u8) -> i32;
```

The number of the type of the array `list`. Two arrays have the same one when the types of their elements are the same.

### `rt_core_send`

```rust
extern "C-unwind" fn rt_core_send(list: *mut u8, core: i32) -> *mut u8;
```

Sends a copy of the array `list` to `core` and gives `list`. It throws a `RangeError` with code `ERR_OUT_OF_RANGE` when
there is no such core, and a `TypeError` with code `ERR_NOT_SENDABLE` when something that the list reaches has no copy: a
promise, a symbol or a weak reference. The copy of an error has no stack.

### `rt_core_next`

```rust
extern "C" fn rt_core_next() -> i32;
```

What came first: -2 for a list, -3 when the modules of this core are initialized, -1 for nothing, and the number of a core
when that core stopped before it got something that this one sent. A list stays until `rt_core_take`; anything else is
taken. The runtime gives -3 once on each core.

### `rt_core_take`

```rust
extern "C-unwind" fn rt_core_take(made: *mut u8) -> *mut u8;
```

The list that came first, made in the heap of the current core. The objects with fields that it reaches are added to `made`,
an empty array of objects of the heap, as in `rt_clone_list`. A call when `rt_core_next` does not give -2 ends the process.

### `rt_core_wait`

```rust
extern "C" fn rt_core_wait(promise: *mut u8);
```

Fulfils `promise`, a pending promise of the heap without a value, when something comes, or at once when something is there.
Only one promise waits on each core.

### `rt_core_asked`

```rust
extern "C" fn rt_core_asked(more: i32);
```

Adds `more`, which may be negative, to the number of answers that the core waits for. An executable goes on until that
number is 0 on every core.

## The values of a cache

`std/cache/` calls them for the results that it keeps (066 FR-002). A value goes with all that it reaches, as in
`rt_core_send`.

### `rt_value_key`

```rust
extern "C-unwind" fn rt_value_key(value: *mut u8) -> *mut u8;
```

A text that says what `value` has. Two values have the same text only when they are equal, with the same types and the same
objects reached twice. A value without a copy throws a `TypeError` with code `ERR_NOT_SENDABLE`.

### `rt_value_size`

```rust
extern "C" fn rt_value_size(value: *mut u8) -> i64;
```

The bytes that `value` takes in the heap, without what is in read-only memory; 0 for one without a copy.
