# Contract: promises and turns of the C ABI of `rt-abi`

The entry points of [`rt-abi`](api-rt-abi.md) that settle promises, queue microtasks and park a turn.

### `rt_need_preempt`

```rust
extern "C" fn rt_need_preempt() -> bool;
```

The engine's preemption flag. `rt-engine` defines the symbol and every rt program links it; `rt-abi` lists
it in the ABI without defining it again.

### `rt_preempt_monitor`

```rust
extern "C" fn rt_preempt_monitor() -> *const PreemptionMonitor;
```

Where the preemption flag of the thread is: two integers of 32 bits, aligned to 8 bytes, that differ when the turn has to
yield. It stays the same while a turn runs, so a release build asks for it once in each function and its loops read the flag
without a call. `rt-engine` defines this symbol too.

### `rt_preempt_yield`

```rust
extern "C-unwind" fn rt_preempt_yield();
```

Parks the running turn: gives the core to the reactor, and returns when the turn goes on. The turn keeps its
stack, its arena, its trace context and its microtasks. It returns at once when the core has 32 turns parked, or when no
turn runs.

### `rt_promise_new`

```rust
extern "C-unwind" fn rt_promise_new(type_id: u32, region: u8) -> *mut u8;
```

Creates a pending promise of a registered type, in the region the escape analysis chose.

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

Rejects the promise and queues its continuations in the same way. When the microtasks of the core are done, a rejection
without a handler goes once to the function that the runtime gives to `rejection::set_report`.

### `rt_promise_adopt`

```rust
extern "C" fn rt_promise_adopt(promise: *mut u8, followers: *mut u8);
```

Makes a pending promise stand for an object of the program with a `then`. `followers` lists what follows
it; `std/lang/promise.ts` settles them at the same time as the promise.

### `rt_promise_followers`

```rust
extern "C" fn rt_promise_followers(promise: *mut u8) -> *mut u8;
```

The list given to `rt_promise_adopt`, or null when the promise is settled or stands for no object. Whoever asks for it
follows the promise, so its rejection has a handler.

### `rt_await`

```rust
extern "C-unwind" fn rt_await(state: *mut u8, promise: *mut u8, resume: extern "C-unwind" fn(*mut u8));
```

Runs `resume(state)` in a microtask once the promise is settled, also when it is already. It runs in
the arena of the state, or without one when the state is in the heap. When the arena of the
state ends before, for example because the request was cancelled, nothing runs.

### `rt_microtask_enqueue`

```rust
extern "C" fn rt_microtask_enqueue(f: extern "C-unwind" fn(*mut u8), env: *mut u8);
```

Queues `f(env)` on the current core. It runs in the arena of `env`, or without one when `env` is null or in
the heap, and it does not run when the arena of `env` ends before.
