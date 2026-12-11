# Contract: `rt:sse`

Exports of `rt:sse`.

### `sse`

```ts
function sse<T>(ctx: Ctx, source: AsyncIterable<SseEvent<T> | T>, options?: { retry?: Duration; heartbeat?: Duration; serialize?: (v: T) => string }): Response;
```

`text/event-stream` with `id`, `event`, `data` (JSON by the generated encoder unless a string) and `retry` fields; heartbeat comments every 15 s; `Last-Event-ID` available as `ctx.headers`; each event allocated in a per-event arena (011).

### `SseEvent`

```ts
interface SseEvent<T> { data: T; event?: string; id?: string; retry?: Duration }
```

Behaviour as described; errors carry the stable codes of this specification.

### `EventSource`

```ts
constructor(url: string | URL, init?: { withCredentials?: boolean; headers?: HeadersInit });
```

The WHATWG `EventSource` client with reconnection and `Last-Event-ID` (`onmessage`, `onopen`, `onerror`, `addEventListener`, `close`, `readyState`, `url`).

### `sseClient`

```ts
function sseClient<T>(url: string | URL, options?: { headers?: HeadersInit; signal?: AbortSignal; lastEventId?: string }): AsyncIterable<SseEvent<T>>;
```

Typed client with validation of `data` as JSON of `T`.
