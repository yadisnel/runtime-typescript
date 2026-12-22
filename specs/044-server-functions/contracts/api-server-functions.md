# Contract: server functions

Exports of `rt:http` for server functions; the island hooks `useAction`, `useQuery` and `useStream` are in 043.

### `query`

```ts
function query<I, O>(f: (ctx: Ctx, input: I) => O | Promise<O>, options?: { cache?: Duration | "no-store"; invalidatedBy?: Action<unknown, unknown>[] }): Query<I, O>;
```

Exposed as `GET /_rt/fn/<hash>?i=<input>` with the input encoded as compact JSON in the query (POST when the encoded input exceeds 2 KiB); the response carries an `ETag` of its body and honours `If-None-Match`; `cache` sets `Cache-Control: private, max-age`.

### `action`

```ts
function action<I, O>(f: (ctx: Ctx, input: I) => O | Promise<O>, options?: { invalidates?: Query<unknown, unknown>[] | "page"; csrf?: boolean; bodyLimit?: i64; rateLimit?: { limit: i32; window: Duration } }): Action<I, O>;
```

Exposed as `POST /_rt/fn/<hash>`; from a `<form>` without JavaScript it accepts `application/x-www-form-urlencoded` or multipart, decodes the fields into `I` and answers with a 303 redirect to the referring page (or to a returned `redirect`); with JavaScript it answers JSON. CSRF protection on by default (FR-006).

### `stream`

```ts
function stream<I, O>(f: (ctx: Ctx, input: I) => AsyncIterable<O>, options?: { transport?: "sse" | "ws" }): Stream<I, O>;
```

Exposed as `GET /_rt/fn/<hash>` upgraded to SSE (default) or WebSocket; the connection stays on the core that accepted it (section 9.4); each yielded value is serialized by the generated encoder of `O`.

### `task`

```ts
function task<I extends Sendable>(f: (input: I) => Promise<void>, options?: { retries?: i32; backoff?: Duration; concurrency?: i32; queue?: "core" | RedisBackend | NatsBackend }): Task<I>;
```

A background job with no HTTP endpoint: `Task.prototype.enqueue` puts it on the core's queue (or a Redis or NATS queue shared by every process), runs it with retries and `concurrency` per core, outside any request.

### `Task.prototype.enqueue`

```ts
enqueue(input: I, options?: { delay?: Duration; key?: string }): Promise<void>;
```

`key` deduplicates pending jobs.

### `Query.prototype.call`

```ts
call(ctx: Ctx, input: I): Promise<O>;
```

Calls the function directly on the server (from loaders or other server code), without HTTP.

### `Action.prototype.call`

```ts
call(ctx: Ctx, input: I): Promise<O>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `redirect`

```ts
function redirect(url: string, status?: 303 | 307 | 308): never;
```

Thrown from an action to answer with a redirect in both transports.

### `invalidate`

```ts
function invalidate(...queries: Query<unknown, unknown>[]): void;
```

Inside an action: marks queries whose cached results the client must refetch.

### `FnError`

```ts
class FnError extends HttpError { code: string; fields?: HashMap<string, string[]> }
```

Thrown by a server function to answer a typed error the client receives as an `Error` with `code` and `fields`; validation errors of the input are `FnError` with status 400 and `fields`.
