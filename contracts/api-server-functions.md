# Contract: server functions

Exports of `rt:http` for server functions; the island hooks are `useAction`, `useQuery` and `useStream`. What goes
through the network is in [wire.md](./wire.md). `AnyQuery` and `AnyAction` are the classes that every `Query` and every
`Action` extends, whatever its types are.

### `query`

```ts
function query<I, O>(f: (ctx: Ctx, input: I) => O | Promise<O>, options?: { cache?: Duration | "no-store"; invalidatedBy?: AnyAction[] }): Query<I, O>;
```

Exposed as `GET /_rt/fn/<hash>?i=<input>` with the input encoded as compact JSON in the query (POST when the encoded input exceeds 2 KiB); the response carries an `ETag` of its body and honours `If-None-Match`; `cache` sets `Cache-Control: private, max-age`. Without `cache` the browser asks each time whether its output is still
the same (`private, no-cache`).

### `action`

```ts
function action<I, O>(f: (ctx: Ctx, input: I) => O | Promise<O>, options?: { invalidates?: AnyQuery[] | "page"; csrf?: boolean; bodyLimit?: i64; rateLimit?: { limit: i32; window: Duration } }): Action<I, O>;
```

Exposed as `POST /_rt/fn/<hash>`; from a `<form>` without JavaScript it accepts `application/x-www-form-urlencoded` or multipart, decodes the fields into `I` and answers with a 303 redirect to the referring page (or to a returned `redirect`); with JavaScript it answers JSON. CSRF protection on by default. A form that fails gets the
page of its error. `"page"` in `invalidates` is every query of the page. `I` has no files: the function reads them with
`ctx.req.formData()`, as after `ctx.body`.

`bodyLimit` replaces `limits.body` for this action, and a longer body gets a 413. With `rateLimit`, a client that
makes more than `limit` requests in `window` gets a 429 with `Retry-After`, counted for this action alone, as `rateLimit`
of `rt:http` does. A limit that is not above zero throws a `RangeError` when the program starts.

### `stream`

```ts
function stream<I, O>(f: (ctx: Ctx, input: I) => AsyncIterable<O>, options?: { transport?: "sse" | "ws"; id?: (value: O) => string }): Stream<I, O>;
```

With `id`, each value goes with an id. A client that connects again sends the one of the last value that it got in the
header `Last-Event-ID`, which `f` reads to go on from there. Exposed as `GET /_rt/fn/<hash>` upgraded to SSE (default) or WebSocket; the connection stays on the core that accepted it (section 9.4); each yielded value is serialized by the generated encoder of `O`.

### `task`

```ts
function task<I extends Sendable>(f: (input: I) => Promise<void>, options?: { retries?: i32; backoff?: Duration; concurrency?: i32; queue?: "core" | RedisBackend | NatsBackend; name?: string }): Task<I>;
```

A background job with no HTTP endpoint: `Task.prototype.enqueue` puts it on the core's queue (or a Redis or NATS queue shared by every process), runs it with retries and `concurrency` per core, outside any request.

| Option | Default | Meaning |
| --- | --- | --- |
| `retries` | `3` | How many times a run that fails is tried again. The error of the last attempt goes to the log. |
| `backoff` | 1 s | The wait before the second attempt. Each one after it is twice as long, up to 1 minute. |
| `concurrency` | `10` | How many runs of the task a core has at once. |
| `queue` | `"core"` | Where the runs wait: the core, or the server of a client of `rt:redis` or `rt:nats`, which is what a `RedisBackend` and a `NatsBackend` are. |
| `name` | | What the task is called in that server, the same in every process: letters, digits, `_` and `-`. A shared queue needs it. |

The runs of the core end before the process does, within `shutdown.drain`: those with a `delay` start then. A shared
queue keeps them for another process. When the server of a test closes, a run that fails is not tried again.

In a shared queue every process that has the task takes its runs, and the input goes as MessagePack, so it has to be
a type that `msgpack.decode` takes. A process that does a run says so every 10 seconds. After 30 seconds without a word
another one does it, and that is one more attempt. Each run is done at least once: one whose process ends before
it says that the run ended is done again, so write the function so that a second time with the same input does no harm.

`task` throws a `RangeError` when a shared queue has no `name`, a name with other characters or that of another task of the
program. A program makes its tasks when it starts, so it does not start.

A run does not end with the request that asked for it, in any of the queues.

### `Task.prototype.enqueue`

```ts
enqueue(input: I, options?: { delay?: Duration; key?: string }): Promise<void>;
```

The run gets a copy of `input`. `key` deduplicates pending jobs: while a run with a key waits to start, another one with it
is not added.

### `Query.prototype.call`

```ts
call(ctx: Ctx, input: I): Promise<O>;
```

Calls the function directly on the server (from loaders or other server code), without HTTP.

### `Action.prototype.call`

```ts
call(ctx: Ctx, input: I): Promise<O>;
```

The same for an action. It checks no token and invalidates nothing.

### `ServerFunction.prototype.url`

```ts
get url(): string;
```

The path that calls a query, an action or a stream, such as the `action` of a form. One that no `*.server.ts` file exports
throws `TypeError` with the code `ERR_FN_PRIVATE`.

### `csrfToken`

```ts
function csrfToken(ctx: Ctx): string;
```

The CSRF token of the browser, for the field `rt-csrf` of a form that is not a `Form`. A browser without one gets it in a
cookie with the answer.

### `redirect`

```ts
function redirect(url: string, status?: 303 | 307 | 308, options?: { hosts?: readonly string[] }): never;
```

Thrown from an action or a query to answer with a redirect in both transports. As in `Ctx.prototype.redirect`, `url` is of the host
of the request or of one of `hosts`.

### `invalidate`

```ts
function invalidate(ctx: Ctx, ...queries: AnyQuery[]): void;
```

Inside an action: marks queries whose cached results the client must refetch.

### `FnError`

```ts
class FnError extends HttpError {
  constructor(status: i32, code: string, message?: string, options?: HttpErrorOptions & { fields?: HashMap<string, string[]> });
  code: string;
  fields: HashMap<string, string[]> | undefined;
}
```

Thrown by a server function to answer a typed error the client receives as an `Error` with `code` and `fields`; validation errors of the input are `FnError` with status 400, the code `ERR_VALIDATION` and
`fields`. An error of 500 or more goes to the log and the client reads nothing of it, unless `expose` is true.
