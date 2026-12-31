# Contract: `rt:sync`

Exports of `rt:sync`.

### `Channel`

```ts
constructor(capacity?: i32);
```

A channel between tasks of one core; for other cores use `submitTo` or `channel`. `capacity` is how many values wait in
it, 0 by default: a value then goes from `send` to `recv` without waiting in between. A negative `capacity` is a
`RangeError` with code `ERR_INDEX_RANGE`.

### `Channel.prototype.send`

```ts
send(v: T): Promise<void>;
```

Waits while the channel is full (backpressure), in the order of the calls. Without capacity it waits until a `recv`
takes the value. It rejects with an `Error` with code `ERR_CHANNEL_CLOSED` when the channel is closed, or when it closes
before the value has a place.

### `Channel.prototype.trySend`

```ts
trySend(v: T): boolean;
```

Gives the value to the channel when `send` would not wait, and says whether it did. A closed channel takes none.

### `Channel.prototype.recv`

```ts
recv(): Promise<T | undefined>;
```

The next value, in the order they were sent. `undefined` once closed and empty.

### `Channel.prototype.tryRecv`

```ts
tryRecv(): T | undefined;
```

The next value when `recv` would not wait, and `undefined` otherwise.

### `Channel.prototype.close`

```ts
close(): void;
```

No more values come in. Those that have a place can still be received. A `recv` that waits gives `undefined`, and a
`send` that waits rejects with code `ERR_CHANNEL_CLOSED`. A second call does nothing.

### `Channel.prototype.closed`

```ts
readonly closed: boolean;
```

Whether `close` was called. The channel may still have values.

### `Channel.prototype.length`

```ts
readonly length: i32;
```

How many values have a place in the channel. Those of a `send` that waits are not counted.

### `Channel.prototype.[Symbol.asyncIterator]`

```ts
[Symbol.asyncIterator](): AsyncIterator<T>;
```

Receives values until the channel is closed and empty. A value `undefined` does not end it. Several iterators share the
values: each one goes to one of them.

### `Semaphore`

```ts
constructor(permits: i32);
```

`permits` is how many permits there are. One that is not positive is a `RangeError` with code `ERR_PERMITS`.

### `Semaphore.prototype.acquire`

```ts
acquire(n?: i32, signal?: AbortSignal): Promise<Permit>;
```

Waits for `n` permits, 1 by default, in the order of the calls: one that asks for few does not go before one that waits
for more. It rejects with a `RangeError` with code `ERR_PERMITS` when `n` is not positive or is more than the semaphore
has. When `signal` aborts first, it leaves the line and rejects with the reason of the signal.

### `Semaphore.prototype.tryAcquire`

```ts
tryAcquire(n?: i32): Permit | null;
```

The permits when `acquire` would not wait, and `null` otherwise. The numbers that `acquire` rejects make it throw the
same error.

### `Semaphore.prototype.available`

```ts
readonly available: i32;
```

How many permits nobody has.

### `Semaphore.prototype.withPermit`

```ts
withPermit<T>(f: () => Promise<T>): Promise<T>;
```

Calls `f` with one permit, and releases it when its promise settles or when `f` throws.

### `Permit.prototype.release`

```ts
release(): void;
```

Gives the permits back. A second call does nothing. Also called by `using`.

### `AsyncLock`

```ts
constructor();
```

An open lock.

### `AsyncLock.prototype.lock`

```ts
lock(signal?: AbortSignal): Promise<LockGuard>;
```

Mutual exclusion across `await` points within one core, in the order of the calls. The guard opens the lock with
`release()` or with `using`. When `signal` aborts first, it leaves the line and rejects with the reason of the signal.
The lock is not reentrant: a task that has it and asks for it again waits for ever.

### `AsyncLock.prototype.tryLock`

```ts
tryLock(): LockGuard | null;
```

The guard when `lock` would not wait, and `null` otherwise.

### `AsyncLock.prototype.withLock`

```ts
withLock<T>(f: () => Promise<T>): Promise<T>;
```

Calls `f` with the lock, and opens it when its promise settles or when `f` throws.

### `AsyncLock.prototype.locked`

```ts
readonly locked: boolean;
```

Whether a task has the lock.

### `Notify`

```ts
constructor();
```

Wakes tasks without giving them a value.

### `Notify.prototype.notifyOne`

```ts
notifyOne(): void;
```

Wakes the task that has waited longest. When none waits, the next `wait` ends at once; several calls without a task that
waits count as one.

### `Notify.prototype.notifyAll`

```ts
notifyAll(): void;
```

Wakes every task that waits. It leaves nothing for a later `wait`.

### `Notify.prototype.wait`

```ts
wait(signal?: AbortSignal): Promise<void>;
```

Waits for a notification. When `signal` aborts first, it rejects with the reason of the signal and takes no
notification.

### `OnceCell`

```ts
constructor();
```

A cell without a value.

### `OnceCell.prototype.get`

```ts
get(): T | undefined;
```

The value, or `undefined` before the cell has one.

### `OnceCell.prototype.getOrInit`

```ts
getOrInit(f: () => Promise<T>): Promise<T>;
```

The value of the cell. Without one, it calls `f` and keeps what it gives. Concurrent callers on the core wait for one
initialization, which goes on when the request that began it ends. When it fails, all of them get its error and the cell stays empty, so the next call tries again.

### `OnceCell.prototype.set`

```ts
set(v: T): boolean;
```

Gives the cell its value, and says whether it did: a cell that has one, or that `getOrInit` is initializing, keeps its
own.

### `select`

```ts
function select<T extends { [K in keyof T]: Promise<unknown> }>(branches: T, signal?: AbortSignal): Promise<SelectResult<T>>;
```

Resolves with the key and value of the first branch to settle, and rejects with its error when it is rejected. The
others keep running unless they observe the signal; an error of theirs is ignored. Of several that are settled already,
the first in the order of the object wins. When `signal` aborts first, it rejects with the reason of the signal. Without
branches it waits for the signal.
