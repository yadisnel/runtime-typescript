# Contract: `rt:core`

Exports of `rt:core`.

### `cores`

```ts
function cores(): CoreId[];
```

Every core of the process, in order.

### `coreId`

```ts
function coreId(): CoreId;
```

The current core.

### `coreCount`

```ts
function coreCount(): i32;
```

Behaviour as described; errors carry the stable codes of this specification.

### `submitTo`

```ts
function submitTo<T extends Sendable>(core: CoreId, f: () => T | Promise<T>): Promise<T>;
```

Runs `f` on `core` and returns its result here. `f` may capture only `Sendable` values, which are copied (or moved when the compiler proves the sender no longer uses them); anything else is `core::not-sendable` at compile time. The result is copied back.

### `mapCores`

```ts
function mapCores<T extends Sendable>(f: () => T | Promise<T>): Promise<T[]>;
```

Runs `f` on every core and gathers the results in core order.

### `local`

```ts
function local<T>(init: () => T): () => T;
```

A value per core, created lazily on first access on each core (section 12.3).

### `channel`

```ts
function channel<T extends Sendable>(name: string, options?: { backend?: "local" | RedisBackend | NatsBackend; capacity?: i32 }): BroadcastChannel<T>;
```

Broadcast to every core of the process (`local`) or of every process sharing the backend (Redis pub/sub or NATS subject `rt.<name>`), each message copied to each core (section 9.4).

### `BroadcastChannel`

```ts
private constructor();
```

Behaviour as described; errors carry the stable codes of this specification.

### `BroadcastChannel.prototype.publish`

```ts
publish(message: T): Promise<void>;
```

Delivered to subscribers on every core, including the sender's.

### `BroadcastChannel.prototype.subscribe`

```ts
subscribe(handler: (message: T) => void | Promise<void>): Subscription;
```

Runs on the subscriber's core.

### `BroadcastChannel.prototype.messages`

```ts
messages(): AsyncIterable<T>;
```

Bounded per core by `capacity` (default 1024); when full, the oldest message is dropped and `rt_channel_dropped_total` grows.

### `BroadcastChannel.prototype.close`

```ts
close(): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Subscription.prototype.unsubscribe`

```ts
unsubscribe(): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Sendable`

```ts
type Sendable = primitive | string | Bytes | readonly Sendable[] | object | Map<Sendable, Sendable> | Set<Sendable> | Vec<Sendable> | HashMap<Sendable, Sendable> | Date | decimal;
```

Values that can be copied between cores: no closures, promises, sockets or handles. An object type is sendable when its fields are, which the compiler checks (FR-003).
