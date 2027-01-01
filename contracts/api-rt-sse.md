# Contract: `rt:sse`

Exports of `rt:sse`.

### `sse`

```ts
function sse<T>(ctx: Ctx, source: AsyncIterable<SseEvent<T> | T>, options?: { retry?: Duration; heartbeat?: Duration; serialize?: (v: T) => string }): Response;
```

`text/event-stream` with `id`, `event`, `data` (JSON by the generated encoder unless a string) and `retry` fields; heartbeat comments every 15 s; `Last-Event-ID` available as `ctx.headers`; what each event allocates goes to the heap of the core, so the arena of the request does not grow with the events.

A value is an `SseEvent` when it is an object with `data` and no other name than `event`, `id` and `retry`. Any other value is the data of an event of the type `message`; to send an object with those names, put it in the `data` of an event. A text goes in one `data` field for each of its lines, and the breaks and the zeros of `id` and `event` go away. A value that `serialize` cannot write ends the stream with an `error` event, and the source too. `serialize` writes the data in place of JSON, `retry` goes before the first event, and `heartbeat` changes the 15 seconds.

The answer has `Cache-Control: no-store` and `X-Accel-Buffering: no`. It ends when `source` does, and then an `EventSource` connects again. A `source` that fails ends it with an event of the type `error`: its data is the message of an `HttpError` that the client may read, and otherwise it is empty and the error goes to the log. When the client leaves, `source` ends with `return()`, and the error of a call that ended for that goes nowhere. When the server ends, the last event is of the type `shutdown`, without data, and `source` ends in the same way.

### `SseEvent`

```ts
interface SseEvent<T> { data: T; event?: string; id?: string; retry?: Duration }
```

One event: its data, its type (`message` by default), its id and the time that the client waits before it connects again.

### `EventSource`

```ts
constructor(url: string | URL, init?: { withCredentials?: boolean; headers?: HeadersInit });
```

The WHATWG `EventSource` client with reconnection and `Last-Event-ID` (`onmessage`, `onopen`, `onerror`, `addEventListener`, `close`, `readyState`, `url`). It connects again after 3 seconds, or after the time that the server gave last, when a connection fails or ends, also when it ends because an event or an id is too long. An answer with another status than 200 or another type than `text/event-stream` ends it. Its URL may name a private address. `withCredentials` changes nothing, because there are no cookies.

### `sseClient`

```ts
function sseClient<T>(url: string | URL, options?: { headers?: HeadersInit; signal?: AbortSignal; lastEventId?: string }): AsyncIterable<SseEvent<T>>;
```

The events of one answer, with `data` as a `T`. A `T` that may be the text of `data` gets it as it is, as a `string` does; for any other one the text is JSON, and one that is not of a `T` throws a `ValidationError` or a `SyntaxError`. `retry` is in the event with which it changes.

The request goes when the program asks for the first event, and leaving the loop closes the connection. There is no other connection: the loop ends with the answer, and `lastEventId` goes on from an event in another call. `signal` ends the loop with its reason. The URL may name a private address. An answer with another status than 200 throws an `HttpClientError`, and one of another type than `text/event-stream` a `TypeError` with the code `ERR_SSE_TYPE`. An event of more than 16 MiB, or an `id` of more than 4096 bytes, throws a `NetError` with the code `ERR_HTTP_PROTOCOL`: each event after an `id` repeats it.
