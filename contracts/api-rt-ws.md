# Contract: `rt:ws`

Exports of `rt:ws`.

### `ws.upgrade`

```ts
function upgrade<D = undefined>(ctx: Ctx, handlers: { open?: (s: ServerSocket<D>) => void; message?: (s: ServerSocket<D>, data: string | Bytes) => void | Promise<void>; close?: (s: ServerSocket<D>, code: i32, reason: string) => void; error?: (s: ServerSocket<D>, e: Error) => void }, options?: { protocols?: string[]; maxMessage?: i64; maxBuffered?: i64; idleTimeout?: Duration; compress?: boolean; origins?: string[]; data?: D }): Response;
```

RFC 6455 handshake on the engine's WebSocket server; the connection stays on the core that accepted it; `permessage-deflate` when `compress`. The program returns the answer, and the WebSocket starts when the server has it. The request goes on until the end of the WebSocket, and its time does not count. Only HTTP/1.1 has WebSockets.

A request that asks for no WebSocket throws an `HttpError` with the status 426, as one of another version than 13 does, and a wrong handshake one with 400. A page of another site may not connect, because the browser sends the cookies of the person with the request: its `Origin` gives a 403 unless `origins` has it or has `*`.

`protocols` goes in the order that the program prefers. `maxMessage` is 1 MiB by default, and a longer message ends the WebSocket with 1009. `idleTimeout` ends with 1000 the WebSocket of a client that sends no message for that time; without it, there is no limit. `data` is the first value of `ServerSocket.prototype.data`.

The handlers run one after another: the message that follows waits for the promise of `message`, and with 64 messages or 1 MiB waiting the server reads no more from the client. `close` runs once, after the last message, with 1006 when the connection ended without a word. A handler that throws ends the WebSocket with 1011, and the ones for the messages do not run again; the error goes to `error`, or to the log when there is none. When the server ends, each WebSocket ends with 1001.

### `ws.connect`

```ts
function connect(url: string | URL, options?: { protocols?: string[]; headers?: HeadersInit; timeout?: Duration; maxMessage?: i64; compress?: boolean; tls?: Pick<TlsClientOptions, "ca" | "cert" | "crl" | "key">; signal?: AbortSignal }): Promise<ClientSocket>;
```

A client socket with an async iterator of messages. The URL is of `ws:`, `wss:`, `http:` or `https:`, without a fragment or credentials, and the protocols are different tokens; the rest throws a `SyntaxError`. `timeout` is for the connection and its handshake, 10 seconds by default; `maxMessage` is 16 MiB by default; `compress` asks for `permessage-deflate` and is `true` by default. `signal` ends the attempt with its reason; a WebSocket that has started goes on. A server that starts no WebSocket gives a `NetError` with the code `ERR_WS_HANDSHAKE`.

### `ServerSocket`

```ts
private constructor();
```

A WebSocket that `ws.upgrade` accepted. `ServerSocket<D>` has a value of the program, of the type `D`.

### `ServerSocket.prototype.send`

```ts
send(data: string | Bytes | Uint8Array): void;
```

Queued with backpressure: `bufferedAmount` grows; over `maxBuffered` (an option of `ws.upgrade`, 4 MiB by default) the socket is closed with 1009. The answers to the pings of the client count too. After the end of the WebSocket the message goes to nobody, as with `WebSocket`.

### `ServerSocket.prototype.close`

```ts
close(code?: i32, reason?: string): void;
```

Ends the WebSocket, without a code when there is none. The messages that the client had sent still come, and `close` runs when the client answers, or after 5 seconds. Ending it twice does nothing. A code that no end has, or a reason of more than 123 bytes, throws a `RangeError` with the code `ERR_WS_ARGUMENT`.

### `ServerSocket.prototype.ping`

```ts
ping(data?: Bytes): void;
```

Sends a ping of 125 bytes at most; more throws a `RangeError` with the code `ERR_WS_ARGUMENT`. The server sends one by itself to a client that has said nothing for 30 s, and ends the connection of one that does not answer in another 30 s.

### `ServerSocket.prototype.bufferedAmount`

```ts
readonly bufferedAmount: i64;
```

The bytes, frames included, that the client has not taken.

### `ServerSocket.prototype.protocol`

```ts
readonly protocol: string;
```

The protocol that the two sides chose, empty for none.

### `ServerSocket.prototype.data`

```ts
data: D;
```

Per-connection typed state. It is the `data` of the options until the program sets it.

### `ServerSocket.prototype.messages`

```ts
messages(): AsyncIterable<string | Bytes>;
```

Alternative to the `message` handler, which gets no message while a loop reads them. The loop ends with the WebSocket; leaving it before lets the WebSocket go on.

### `ServerSocket.prototype.subscribe`

```ts
subscribe(topic: string): void;
```

Joins a per-core topic; `ws.publish` sends to every subscribed socket on every core through `rt:core` channels.

### `ServerSocket.prototype.unsubscribe`

```ts
unsubscribe(topic: string): void;
```

Leaves a topic. The end of the WebSocket leaves all of them.

### `ws.publish`

```ts
function publish(topic: string, data: string | Bytes): Promise<void>;
```

Copies the message to every core once and to each local subscriber. It is settled when every core has it, and the messages of one core keep their order.

### `ws.share`

```ts
function share(backend: ChannelBackend<TopicMessage>): void;
```

Takes what `ws.publish` sends to every process that uses the same server, and theirs to the WebSockets of this one, through
`redis.channels(client)` or `nats.channels(client)`. A program calls it once when it starts. After the first topic or the
first message it is a `TypeError` with code `ERR_CHANNEL_TYPE`. What is published while the connection is lost does not come.

### `TopicMessage`

```ts
interface TopicMessage { topic: string; data: string | Bytes }
```

What the backend of `ws.share` takes from one process to another.

### `ClientSocket`

```ts
private constructor();
```

`ws.connect` makes it.

### `ClientSocket.prototype.send`

```ts
send(data: string | Bytes | Uint8Array): Promise<void>;
```

Settled when the system takes the message. After `close` it gives a `NetError` with the code `ERR_WS_CLOSED`.

### `ClientSocket.prototype.close`

```ts
close(code?: i32, reason?: string): Promise<void>;
```

Waits for the other side, for 5 seconds at most. The messages that came before its end stay for the iterator. A code other than 1000 and those from 3000 to 4999 gives `ERR_WS_ARGUMENT`, as a reason of more than 123 bytes does.

### `ClientSocket.prototype.[Symbol.asyncIterator]`

```ts
[Symbol.asyncIterator](): AsyncIterator<string | Bytes>;
```

The messages until the end of the WebSocket. A connection that ends without a word throws a `NetError` with the code `ECONNRESET`.

### `ClientSocket.prototype.protocol`

```ts
readonly protocol: string;
```

The protocol that the server chose, empty for none.

### `WebSocket`

```ts
constructor(url: string | URL, protocols?: string | string[]);
```

The standard WHATWG `WebSocket` client class (`send`, `close`, `readyState`, `binaryType`, `bufferedAmount`, `protocol`, `extensions`, `onopen`, `onmessage`, `onclose`, `onerror`, `addEventListener`), for code shared with browsers. Its URL may name a private address, as the one of `ws.connect`, and its user and password are not sent. `extensions` is `permessage-deflate` or empty. `send` takes a text, an `ArrayBuffer`, a view of one or a `Blob`. `binaryType` is `"blob"` at first, as the standard says.
