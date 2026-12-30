# Contract: calls of the C ABI of `rt-abi` to the native modules

The entry points of [`rt-abi`](api-rt-abi.md) through which a module of `std/` asks its crate `rt-std-*` for an operation:
reading a file, opening a connection, looking up a name.

A call has a number, which no other call of the core gets. The program gives it its arguments in order, starts it and
reads its answer once its promise is settled. The arguments and the answer are lists of integers, of texts and of bytes;
what each place means is agreed between the module and its crate. A call that a request started ends with that request,
and its operation stops.

A crate gives its operations with a `Module` of `rt_abi::calls`, whose address is what [its function](api-native-modules.md)
`rt_<name>_module` gives. What the program keeps open is in a `Table` of the same module, and `finish_now` runs an
operation where no core runs the futures: one that would wait fails.

A `Module` also says what happens to each operation when nobody waits for its request, with `at_end`:

- `Stops`: it goes on while the code of the request does, and is forgotten with the request.
- `Follows`: it stops when the client leaves or the time of the request is over, and its call fails. The answer has one
  integer, 1 for the client, 2 for the time and 3 for a request that has ended, and no text.
- `Finishes`: it cannot stop in the middle, as a query of a file, and the request waits for it.
- `Closes`: it gives something back. The request waits for it too, also when it starts late.

A request ends when no operation of the last three kinds runs. Five seconds after its end the operations that follow it
stop again, and those that it starts fail, except the ones that close.

### `rt_call_new`

```rust
extern "C" fn rt_call_new(module: i64, operation: i64) -> i64;
```

The number of a new call of the operation `operation` of the module at the address `module`.

### `rt_call_put_number`

```rust
extern "C" fn rt_call_put_number(id: i64, value: i64);
```

Adds an integer to the arguments of a call that has not started. A call that is not there takes nothing.

### `rt_call_put_text`

```rust
extern "C" fn rt_call_put_text(id: i64, text: *mut u8);
```

The same for a text. A lone surrogate becomes U+FFFD.

### `rt_call_put_bytes`

```rust
extern "C" fn rt_call_put_bytes(id: i64, bytes: *mut u8, start: i64, end: i64);
```

The same for a copy of the bytes from `start` to `end` of an array of `u8`.

### `rt_call_start`

```rust
extern "C" fn rt_call_start(promise: *mut u8, id: i64);
```

Starts the call and settles `promise`, a pending promise of the heap without a value, when the operation ends, well or not.

### `rt_call_now`

```rust
extern "C" fn rt_call_now(id: i64);
```

Runs an operation that never waits, and comes back with its answer.

### `rt_call_cancel`

```rust
extern "C" fn rt_call_cancel(id: i64);
```

Stops a started call, which ends as a failed one with an empty answer. A call that has ended stays as it is. The operation
is dropped before it runs again, so it opens nothing that the program would not know of.

### `rt_call_failed`

```rust
extern "C" fn rt_call_failed(id: i64) -> u8;
```

Whether the operation failed, 0 or 1. The answer then says why.

### `rt_call_number`

```rust
extern "C" fn rt_call_number(id: i64, place: i64) -> i64;
```

The integer at `place` in the answer, or 0 when it has none there.

### `rt_call_text`

```rust
extern "C-unwind" fn rt_call_text(id: i64, place: i64, region: u8) -> *mut u8;
```

The text at `place` in the answer, or an empty one when it has none there.

### `rt_call_texts`

```rust
extern "C-unwind" fn rt_call_texts(id: i64, region: u8) -> *mut u8;
```

All the texts of the answer, in an array.

### `rt_call_bytes`

```rust
extern "C-unwind" fn rt_call_bytes(id: i64, place: i64, region: u8) -> *mut u8;
```

The bytes at `place` in the answer, as an array of `u8` that the program may keep; an empty one when it has none there. The
answer gives them once. An array that the operation filled in the heap is given as it is, whatever `region` says.

### `rt_call_end`

```rust
extern "C" fn rt_call_end(id: i64);
```

Forgets the call and its answer.

### `rt_task_context`

```rust
extern "C" fn rt_task_context() -> i64;
```

The number of the running code: the one that `rt_task_context_set` gave it, or 0. A microtask has that of the code that
queued it, and what goes on after an `await` that of the code that waited (053 FR-004).

### `rt_task_context_set`

```rust
extern "C" fn rt_task_context_set(context: i64) -> i64;
```

Gives the running code the number `context`, and gives the one it had. The code that waits already keeps its own.
### `rt_lifecycle_module`

```rust
extern "C" fn rt_lifecycle_module() -> i64;
```

The steps of the life of the process that `rt:http` waits for (054), in `rt-abi`: the runtime makes them come. A program
that waits for one may end.
