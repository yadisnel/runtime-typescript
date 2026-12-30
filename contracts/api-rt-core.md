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

How many cores the process has.

### `submitTo`

```ts
function submitTo<T extends Sendable>(core: CoreId, f: () => T | Promise<T>): Promise<T>;
```

Runs `f` on `core` and returns its result here. `f` may capture only `Sendable` values, which are copied; anything else is `core::not-sendable` at compile time. A write to a captured variable changes the copy.
The variables at the top level of a module are not captured: `f` reads those of `core`, and runs once the modules of that core are initialized. A core that calls `submitTo` or `mapCores` while its modules are initialized runs the calls of the others from then on, because two cores that ask each other would wait for ever. The result is copied back, and so is the error when `f` fails, without its stack.

`f` is written in the call or is a function declared at the top level of a module. On the current core `f` runs in a
microtask and nothing is copied. It rejects with a `RangeError` with code `ERR_OUT_OF_RANGE` when there is no such core, and
with an `Error` with code `ERR_CORE_STOPPED` when the core stops before it answers.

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
function channel<T extends Sendable>(name: string, options?: { backend?: "local" | ChannelBackend<T>; capacity?: i32 }): BroadcastChannel<T>;
```

Broadcast to every core of the process (`local`) or of every process sharing the backend (Redis pub/sub or NATS subject `rt.<name>`), each message copied to each core (section 9.4).

With a backend, a message reaches each core that has opened the channel with it, through a subscription of that core, and goes as MessagePack. What is published while a connection is lost does not come: the core reports the loss in the log and connects again, after 1 s at first and 30 s at most. Opening a channel with a backend and another with the same name without one is `ERR_CHANNEL_TYPE`.

### `ChannelBackend`

```ts
interface ChannelBackend<T> { publish(channel: string, message: T): Promise<void>; messages(channel: string): AsyncIterable<T> }
```

What takes the messages of a channel to other processes. `redis.channels<T>(client)` and `nats.channels<T>(client)` make one (037), and so can a program.

### `BroadcastChannel`

```ts
private constructor();
```

What `channel` returns. Two channels with one name are the same channel, and their messages are of one type: opening one
with another type on a core throws a `TypeError` with code `ERR_CHANNEL_TYPE`.

### `BroadcastChannel.prototype.publish`

```ts
publish(message: T): Promise<void>;
```

Gives a copy of the message to the subscribers of every core, including the sender's, and resolves when each core has given
it to its own. The subscribers of one core get the same copy.

### `BroadcastChannel.prototype.subscribe`

```ts
subscribe(handler: (message: T) => void | Promise<void>): Subscription;
```

Calls `handler` on the subscriber's core with each message from then on. An error of `handler` is an unhandled rejection.

### `BroadcastChannel.prototype.messages`

```ts
messages(): AsyncIterable<T>;
```

Bounded per core by `capacity` (default 1024); when full, the oldest message is dropped and `rt_channel_dropped_total` grows.

### `BroadcastChannel.prototype.close`

```ts
close(): void;
```

Ends the subscriptions and the loops that this object opened on this core; a loop still gets the messages that wait for it.
`publish`, `subscribe` and `messages` then fail with an `Error` with code `ERR_CHANNEL_CLOSED`. A second call does nothing.

### `Subscription.prototype.unsubscribe`

```ts
unsubscribe(): void;
```

The handler gets no more messages. A second call does nothing.

### `Sendable`

```ts
type Sendable = primitive | string | Bytes | readonly Sendable[] | object | Map<Sendable, Sendable> | Set<Sendable> | Vec<Sendable> | HashMap<Sendable, Sendable> | Date | decimal;
```

Values that can be copied between cores: no closures, promises, sockets or handles. An object type is sendable when its fields are, which the compiler checks (FR-003).
