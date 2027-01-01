# Contract: `rt:nats`

Exports of `rt:nats`.

### `nats.channels`

```ts
function channels<T>(client: NatsClient): ChannelBackend<T>;
```

The backend with which a `channel` of `rt:core` reaches the processes that use the same server.

### `nats.connect`

```ts
function connect(servers: string | string[], options?: { name?: string; token?: string; user?: string; password?: string; nkey?: string; creds?: string; tls?: TlsClientOptions; reconnect?: boolean }): Promise<NatsClient>;
```

NATS client: one connection per core, reconnection with jittered backoff, server discovery from `INFO`.

Every server is tried once without a wait. After that the wait of each round doubles from 100 ms to 10 seconds, and each
client takes between half of it and all of it. The subscriptions and the requests go on in the next connection. What is
published without a connection waits for one, up to 8 MiB. `nkey` is the seed of a user and `creds` is the text of a
`.creds` file. A server URL has no user or password: the options have them.

### `NatsClient.prototype.publish`

```ts
publish(subject: string, data: string | Bytes, options?: { headers?: Headers; reply?: string }): void;
```

The names of the headers go in lower case, as `Headers` has them, except those of the server, which go as it looks for
them: `Nats-Msg-Id`, `Nats-Rollup`, `Nats-TTL`.

The message goes out on its own, and `flush` waits until the server has it. A wrong subject is a `NatsError`.

### `NatsClient.prototype.subscribe`

```ts
subscribe(subject: string, options?: { queue?: string; max?: i64 }): AsyncIterable<NatsMessage>;
```

Queue groups spread messages across subscribers. The subscription starts with the loop and ends with it. A loop that leaves
64 MiB of messages without reading gets `ERR_NATS_SLOW_SUBSCRIBER`. The subject, the headers and the memory that holds
each message count, so messages without data reach it too. One for a subject that the server does not permit gets
`ERR_NATS_SERVER`.

A header that `Headers` cannot have, which a program in another language may send, is left out of the message.

### `NatsClient.prototype.request`

```ts
request(subject: string, data: string | Bytes, options?: { timeout?: Duration }): Promise<NatsMessage>;
```

Request-reply with a per-core inbox. It waits 5 seconds unless `timeout` says another time, and then throws `ETIMEDOUT`. A subject that the server does not permit is `ERR_NATS_SERVER`.

### `NatsClient.prototype.flush`

```ts
flush(): Promise<void>;
```

Waits until the server has read all that was published. Without a connection it throws `ECONNRESET`, and `ERR_NATS_SERVER` when the
server has refused a message since the last `flush`.

### `NatsClient.prototype.drain`

```ts
drain(): Promise<void>;
```

Ends the subscriptions, waits until the program reads the messages on their way, and closes the client.

### `NatsClient.prototype.close`

```ts
close(): Promise<void>;
```

Closes the connection at once and ends the subscriptions. What is still to send or to read is lost; `drain` waits for it.

### `NatsClient.prototype.jetstream`

```ts
jetstream(): JetStream;
```

The JetStream of the server, over the same connection.

### `NatsMessage`

```ts
class NatsMessage { subject: string; data: Bytes; headers: Headers; reply: string | null; text(): string }
```

`reply` is the subject where a reply goes, or `null` when nobody waits for one.

### `NatsMessage.prototype.respond`

```ts
respond(data: string | Bytes): void;
```

Throws `ERR_NATS_NO_REPLY` when nobody waits for a reply.

### `NatsMessage.prototype.json`

```ts
json<T>(): T;
```

Reads the content as JSON and checks that it is a `T`, as `validate` of `rt:validate` does.

### `JetStream.prototype.publish`

```ts
publish(subject: string, data: string | Bytes, options?: { msgId?: string; expect?: { lastSequence?: i64 } }): Promise<{ stream: string; seq: i64; duplicate: boolean }>;
```

Publishes a message and waits until a stream has it. `msgId` lets the stream drop a second copy, whose answer has
`duplicate`. With `expect.lastSequence` the server refuses the message when the last one of the stream is another.

### `JetStream.prototype.addStream`

```ts
addStream(config: StreamConfig): Promise<StreamInfo>;
```

```ts
interface StreamConfig { name: string; subjects: string[]; retention?: "limits" | "interest" | "workqueue"; storage?: "file" | "memory"; maxMessages?: i64; maxBytes?: i64; maxAge?: Duration; replicas?: i32; duplicateWindow?: Duration }
interface StreamInfo { name: string; messages: i64; bytes: i64; firstSeq: i64; lastSeq: i64; consumers: i64 }
```

Makes a stream. One that is there with the same configuration stays as it is, and with another one it throws
`ERR_NATS_JETSTREAM`.

### `JetStream.prototype.consumer`

```ts
consumer(stream: string, name: string, config?: ConsumerConfig): Promise<Consumer>;
```

```ts
interface ConsumerConfig { filterSubject?: string; deliver?: "all" | "last" | "new"; ackWait?: Duration; maxDeliver?: i64; maxAckPending?: i64 }
```

A durable consumer, whose messages wait for an acknowledgement. Without `config` it is the one with that name, which is made
when it is not there; `config` makes it or changes it.

### `Consumer.prototype.fetch`

```ts
fetch(options?: { max?: i32; expires?: Duration }): AsyncIterable<JsMessage>;
```

Pull consumer: the messages that there are or that come before `expires` (5 seconds), up to `max` (100).

### `Consumer.prototype.consume`

```ts
consume(): AsyncIterable<JsMessage>;
```

The messages that there are and those that come, until the program stops the loop. It asks for 100 messages, and for more
when half of them have come. The requests go again when the server says nothing for 10 seconds.

### `JsMessage`

```ts
class JsMessage { subject: string; data: Bytes; headers: Headers; seq: i64; deliveries: i64; text(): string; json<T>(): T }
```

`seq` is its number in the stream and `deliveries` how many times it was delivered, with this one.

### `JsMessage.prototype.ack`

```ts
ack(): void;
```

The message is done.

### `JsMessage.prototype.nak`

```ts
nak(delay?: Duration): void;
```

The server sends the message again, after `delay` when there is one.

### `JsMessage.prototype.term`

```ts
term(): void;
```

The server never sends the message again.

### `JetStream.prototype.kv`

```ts
kv(bucket: string): Promise<KvBucket>;
```

A bucket, which is made when it is not there. It keeps the last value of each key.

### `KvBucket.prototype.get`

```ts
get(key: string): Promise<{ value: Bytes; revision: i64 } | null>;
```

`null` for a key that nobody wrote or that was deleted.

### `KvBucket.prototype.put`

```ts
put(key: string, value: string | Bytes): Promise<i64>;
```

Gives the number of the change.

### `KvBucket.prototype.create`

```ts
create(key: string, value: string | Bytes): Promise<i64 | null>;
```

Writes the value of a key that has none, also when it was deleted, and gives the number of the change. `null` when the
key has a value, which stays.

### `KvBucket.prototype.update`

```ts
update(key: string, value: string | Bytes, revision: i64): Promise<i64 | null>;
```

Writes the value when the last change of the key is the number `revision`, and gives the number of the new one. `null`
when somebody has changed the key since.

### `KvBucket.prototype.delete`

```ts
delete(key: string): Promise<void>;
```

Marks `key` as deleted: `get` gives `null` and `watch` tells of it. A key that does not exist is no error.

### `KvBucket.prototype.watch`

```ts
watch(key?: string): AsyncIterable<KvEntry>;
```

`KvEntry` has `key: string`, `value: Bytes | null` and `revision: i64`.

The first entries are the last value of each key. A key has letters, digits and `-/_=.`, and `watch` also takes the
wildcards `*` and `>` as whole parts. The `value` of a key that was deleted is `null`.

### `NatsError`

```ts
class NatsError extends Error { code: string }
```

An error of the client, of the server or of the connection.
