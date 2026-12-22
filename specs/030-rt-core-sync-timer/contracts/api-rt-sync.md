# Contract: `rt:sync`

Exports of `rt:sync`.

### `Channel`

```ts
constructor(capacity?: i32);
```

A single-core channel between tasks of one core; for other cores use `submitTo` or `channel`.

### `Channel.prototype.send`

```ts
send(v: T): Promise<void>;
```

Waits while full (backpressure).

### `Channel.prototype.trySend`

```ts
trySend(v: T): boolean;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Channel.prototype.recv`

```ts
recv(): Promise<T | undefined>;
```

`undefined` once closed and empty.

### `Channel.prototype.tryRecv`

```ts
tryRecv(): T | undefined;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Channel.prototype.close`

```ts
close(): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Channel.prototype.closed`

```ts
readonly closed: boolean;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Channel.prototype.length`

```ts
readonly length: i32;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Channel.prototype.[Symbol.asyncIterator]`

```ts
[Symbol.asyncIterator](): AsyncIterator<T>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Semaphore`

```ts
constructor(permits: i32);
```

Behaviour as described; errors carry the stable codes of this specification.

### `Semaphore.prototype.acquire`

```ts
acquire(n?: i32, signal?: AbortSignal): Promise<Permit>;
```

FIFO.

### `Semaphore.prototype.tryAcquire`

```ts
tryAcquire(n?: i32): Permit | null;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Semaphore.prototype.available`

```ts
readonly available: i32;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Semaphore.prototype.withPermit`

```ts
withPermit<T>(f: () => Promise<T>): Promise<T>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Permit.prototype.release`

```ts
release(): void;
```

Also released by `using`.

### `AsyncLock`

```ts
constructor();
```

Behaviour as described; errors carry the stable codes of this specification.

### `AsyncLock.prototype.lock`

```ts
lock(signal?: AbortSignal): Promise<LockGuard>;
```

Mutual exclusion across `await` points within one core.

### `AsyncLock.prototype.tryLock`

```ts
tryLock(): LockGuard | null;
```

Behaviour as described; errors carry the stable codes of this specification.

### `AsyncLock.prototype.withLock`

```ts
withLock<T>(f: () => Promise<T>): Promise<T>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `AsyncLock.prototype.locked`

```ts
readonly locked: boolean;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Notify`

```ts
constructor();
```

Behaviour as described; errors carry the stable codes of this specification.

### `Notify.prototype.notifyOne`

```ts
notifyOne(): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Notify.prototype.notifyAll`

```ts
notifyAll(): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Notify.prototype.wait`

```ts
wait(signal?: AbortSignal): Promise<void>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `OnceCell`

```ts
constructor();
```

Behaviour as described; errors carry the stable codes of this specification.

### `OnceCell.prototype.get`

```ts
get(): T | undefined;
```

Behaviour as described; errors carry the stable codes of this specification.

### `OnceCell.prototype.getOrInit`

```ts
getOrInit(f: () => Promise<T>): Promise<T>;
```

Concurrent callers on the core wait for one initialization.

### `OnceCell.prototype.set`

```ts
set(v: T): boolean;
```

Behaviour as described; errors carry the stable codes of this specification.

### `select`

```ts
function select<T extends { [K in keyof T]: Promise<unknown> }>(branches: T, signal?: AbortSignal): Promise<SelectResult<T>>;
```

Resolves with the key and value of the first branch to settle; the others keep running unless they observe the signal.
