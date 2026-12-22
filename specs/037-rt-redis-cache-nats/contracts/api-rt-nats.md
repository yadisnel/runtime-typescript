# Contract: `rt:nats`

Exports of `rt:nats`.

### `nats.connect`

```ts
function connect(servers: string | string[], options?: { name?: string; token?: string; user?: string; password?: string; nkey?: string; creds?: string; tls?: TlsClientOptions; reconnect?: boolean }): Promise<NatsClient>;
```

NATS client (D-027): one connection per core, reconnection with jittered backoff, server discovery from `INFO`.

Every server is tried once without a wait. After that the wait of each round doubles from 100 ms to 10 seconds, and each
client takes between half of it and all of it. The subscriptions and the requests go on in the next connection. What is
published without a connection waits for one, up to 8 MiB. `nkey` is the seed of a user and `creds` is the text of a
`.creds` file. A server URL has no user or password: the options have them.

### `NatsClient.prototype.publish`

```ts
publish(subject: string, data: string | Bytes, options?: { headers?: Headers; reply?: string }): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `NatsClient.prototype.subscribe`

```ts
subscribe(subject: string, options?: { queue?: string; max?: i64 }): AsyncIterable<NatsMessage>;
```

Queue groups spread messages across subscribers.

### `NatsClient.prototype.request`

```ts
request(subject: string, data: string | Bytes, options?: { timeout?: Duration }): Promise<NatsMessage>;
```

Request-reply with a per-core inbox.

### `NatsClient.prototype.flush`

```ts
flush(): Promise<void>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `NatsClient.prototype.drain`

```ts
drain(): Promise<void>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `NatsClient.prototype.close`

```ts
close(): Promise<void>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `NatsClient.prototype.jetstream`

```ts
jetstream(): JetStream;
```

Behaviour as described; errors carry the stable codes of this specification.

### `NatsMessage.prototype.respond`

```ts
respond(data: string | Bytes): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `NatsMessage.prototype.json`

```ts
json<T>(): T;
```

Behaviour as described; errors carry the stable codes of this specification.

### `JetStream.prototype.publish`

```ts
publish(subject: string, data: string | Bytes, options?: { msgId?: string; expect?: { lastSequence?: i64 } }): Promise<{ stream: string; seq: i64; duplicate: boolean }>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `JetStream.prototype.addStream`

```ts
addStream(config: StreamConfig): Promise<StreamInfo>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `JetStream.prototype.consumer`

```ts
consumer(stream: string, name: string, config?: ConsumerConfig): Promise<Consumer>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Consumer.prototype.fetch`

```ts
fetch(options?: { max?: i32; expires?: Duration }): AsyncIterable<JsMessage>;
```

Pull consumer.

### `Consumer.prototype.consume`

```ts
consume(): AsyncIterable<JsMessage>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `JsMessage.prototype.ack`

```ts
ack(): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `JsMessage.prototype.nak`

```ts
nak(delay?: Duration): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `JsMessage.prototype.term`

```ts
term(): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `JetStream.prototype.kv`

```ts
kv(bucket: string): Promise<KvBucket>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `KvBucket.prototype.get`

```ts
get(key: string): Promise<{ value: Bytes; revision: i64 } | null>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `KvBucket.prototype.put`

```ts
put(key: string, value: string | Bytes): Promise<i64>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `KvBucket.prototype.delete`

```ts
delete(key: string): Promise<void>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `KvBucket.prototype.watch`

```ts
watch(key?: string): AsyncIterable<KvEntry>;
```

The first entries are the last value of each key. A key has letters, digits and `-/_=.`, and `watch` also takes the
wildcards `*` and `>` as whole parts.

Behaviour as described; errors carry the stable codes of this specification.
