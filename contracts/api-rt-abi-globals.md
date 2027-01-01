# Contract: functions of the global scope in the C ABI of `rt-abi`

The entry points of [`rt-abi`](api-rt-abi.md) that `std/lang/globals.ts` and `console.ts` call.

### `rt_timer_new`

```rust
extern "C" fn rt_timer_new() -> i64;
```

The number of a new timer of the current core. It waits for nothing until `rt_timer_wait`.

### `rt_timer_wait`

```rust
extern "C" fn rt_timer_wait(promise: *mut u8, id: i64, delay: i64);
```

Settles `promise`, a pending promise of the heap without a value, when `delay` milliseconds have passed. The timers of a
core end in the order of their times, and those of one time in the order they were set; the microtasks run after each
one. When the timer `id` is cleared, before the call or after it, the promise stays pending.

### `rt_timer_apart`

```rust
extern "C" fn rt_timer_apart(id: i64);
```

Takes the timer `id` out of what `rt_test_timers` gives, which does not clear it either. It is for the timers that the
program has no way to clear, as that of `AbortSignal.timeout`. Any other number does nothing.

### `rt_timer_is_live`

```rust
extern "C" fn rt_timer_is_live(id: i64) -> u8;
```

Whether `rt_timer_clear` has not taken the timer `id`: 0 or 1.

### `rt_timer_clear`

```rust
extern "C" fn rt_timer_clear(id: i64);
```

Clears the timer `id`. Any other number does nothing.

### `rt_clone_list`

```rust
extern "C-unwind" fn rt_clone_list(made: *mut u8, list: *mut u8) -> *mut u8;
```

A copy of the array `list` and of everything it reaches, in the heap, for `structuredClone`. It reads the fields and
the elements of each object with the places of `.rt_types`. An object that is reached twice has one copy. The
copies of the objects with fields are added to `made`, an empty array of objects, so that the caller makes again what
depends on the address of an object. A function, a promise, a generator, a symbol or a weak reference throws a
`TypeError` with code `ERR_NOT_CLONEABLE`.

### `rt_console_write`

```rust
extern "C" fn rt_console_write(text: *mut u8, to_error: u8);
```

Writes `text`, whole lines of `console`, to the standard error when `to_error` is not 0 and to the standard output
otherwise, with U+FFFD for each lone surrogate. `console_entry::set_writer` gives the process another writer before the
cores start: the log. Without one, each text goes to its stream in one write, and an error of the stream
loses the text.

### `rt_console_time`

```rust
extern "C" fn rt_console_time() -> f64;
```

The milliseconds, with their fraction, since the first call in the process, by a monotonic clock.
