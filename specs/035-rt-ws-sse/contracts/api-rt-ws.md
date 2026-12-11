# Contract: `rt:ws`

Exports of `rt:ws`.

### `ws.upgrade`

```ts
function upgrade(ctx: Ctx, handlers: { open?: (s: ServerSocket) => void; message?: (s: ServerSocket, data: string | Bytes) => void | Promise<void>; close?: (s: ServerSocket, code: i32, reason: string) => void; error?: (s: ServerSocket, e: Error) => void }, options?: { protocols?: string[]; maxMessage?: i64; idleTimeout?: Duration; compress?: boolean }): Response;
```

RFC 6455 handshake on the engine's WebSocket server; the connection stays on the core that accepted it; `permessage-deflate` when `compress`.

### `ws.connect`

```ts
function connect(url: string | URL, options?: { protocols?: string[]; headers?: HeadersInit; signal?: AbortSignal }): Promise<ClientSocket>;
```

A client socket with an async iterator of messages.

### `ServerSocket`

```ts
private constructor();
```

Behaviour as described; errors carry the stable codes of this specification.

### `ServerSocket.prototype.send`

```ts
send(data: string | Bytes | Uint8Array): void;
```

Queued with backpressure: `bufferedAmount` grows; over `maxBuffered` (default 4 MiB) the socket is closed with 1009.

### `ServerSocket.prototype.close`

```ts
close(code?: i32, reason?: string): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `ServerSocket.prototype.ping`

```ts
ping(data?: Bytes): void;
```

Pings every 30 s by default to detect dead peers.

### `ServerSocket.prototype.bufferedAmount`

```ts
readonly bufferedAmount: i64;
```

Behaviour as described; errors carry the stable codes of this specification.

### `ServerSocket.prototype.protocol`

```ts
readonly protocol: string;
```

Behaviour as described; errors carry the stable codes of this specification.

### `ServerSocket.prototype.data`

```ts
data: D;
```

Per-connection typed state.

### `ServerSocket.prototype.messages`

```ts
messages(): AsyncIterable<string | Bytes>;
```

Alternative to the `message` handler.

### `ServerSocket.prototype.subscribe`

```ts
subscribe(topic: string): void;
```

Joins a per-core topic; `ws.publish` sends to every subscribed socket on every core through `rt:core` channels.

### `ServerSocket.prototype.unsubscribe`

```ts
unsubscribe(topic: string): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `ws.publish`

```ts
function publish(topic: string, data: string | Bytes): Promise<void>;
```

Copies the message to every core once and to each local subscriber (section 9.4).

### `ClientSocket`

```ts
private constructor();
```

Behaviour as described; errors carry the stable codes of this specification.

### `ClientSocket.prototype.send`

```ts
send(data: string | Bytes | Uint8Array): Promise<void>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `ClientSocket.prototype.close`

```ts
close(code?: i32, reason?: string): Promise<void>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `ClientSocket.prototype.[Symbol.asyncIterator]`

```ts
[Symbol.asyncIterator](): AsyncIterator<string | Bytes>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `ClientSocket.prototype.protocol`

```ts
readonly protocol: string;
```

Behaviour as described; errors carry the stable codes of this specification.

### `WebSocket`

```ts
constructor(url: string | URL, protocols?: string | string[]);
```

The standard WHATWG `WebSocket` client class (`send`, `close`, `readyState`, `binaryType`, `bufferedAmount`, `protocol`, `extensions`, `onopen`, `onmessage`, `onclose`, `onerror`, `addEventListener`), for code shared with browsers.
