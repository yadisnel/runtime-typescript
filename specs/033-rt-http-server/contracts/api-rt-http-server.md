# Contract: `rt:http` server

Exports of `rt:http` for serving. `query`, `action`, `stream` and `task` are in 044.

### `serve`

```ts
function serve(app: FetchApp | Router, options?: ServeOptions): Server;
```

Starts the HTTP server on every core: `port`, `hostname`, `tls` (a `TlsServerConfig`), `http2` (`true` by default with TLS; `"h2c"` for prior knowledge), the limits of D-035, `trustProxy` (CIDRs whose `X-Forwarded-*` and `Forwarded` headers are trusted). `src/main.ts` with a default export is served this way without calling `serve`.

### `Server.prototype.port`

```ts
readonly port: i32;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Server.prototype.stop`

```ts
stop(options?: { drain?: Duration }): Promise<void>;
```

Graceful: stops accepting and drains (054).

### `FetchApp`

```ts
interface FetchApp { fetch(req: Request, ctx: Ctx): Response | Promise<Response> }
```

The handler of section 6.3.

### `route`

```ts
function route<P extends object>(pattern: string, handlers: MethodHandlers<P>): RouteDef<P>;
```

Programmatic routes for applications that do not use `src/routes/`; the pattern syntax is that of the route mapping of 006 (`/users/:id`, `/files/*path`).

### `router`

```ts
function router(routes: RouteDef<object>[], options?: { middleware?: Middleware[]; notFound?: Handler; onError?: ErrorHandler }): Router;
```

Compiled to a decision tree at build time when the routes are a literal array (no regular expressions at run time).

### `middleware`

```ts
function middleware<In extends object, Out extends object>(f: (ctx: Ctx<object, In>, next: () => Promise<Response>) => Promise<Response>): Middleware<In, Out>;
```

The form of section 6.5; what a middleware adds with `ctx.set` is typed in the handlers that run after it through `Out`.

### `Ctx`

```ts
private constructor();
```

Behaviour as described; errors carry the stable codes of this specification.

### `Ctx.prototype.req`

```ts
readonly req: Request;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Ctx.prototype.url`

```ts
readonly url: URL;
```

Parsed once.

### `Ctx.prototype.method`

```ts
readonly method: string;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Ctx.prototype.params`

```ts
readonly params: P;
```

Route parameters converted to the declared types (`i64`, `string`, unions of literals) and validated; a mismatch answers 404 for path parameters.

### `Ctx.prototype.query`

```ts
query<Q>(): Q;
```

The query string decoded into `Q` with the validator of 048; invalid input answers 400 with the problem list.

### `Ctx.prototype.body`

```ts
body<B>(): Promise<B>;
```

Decodes JSON, form or multipart bodies into `B` by content type with validation; 415 for other types, 413 over the limit, 400 on validation errors.

### `Ctx.prototype.headers`

```ts
readonly headers: Headers;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Ctx.prototype.cookies`

```ts
readonly cookies: Cookies;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Ctx.prototype.ip`

```ts
readonly ip: string;
```

Client address, from trusted proxy headers when `trustProxy` matches.

### `Ctx.prototype.traceId`

```ts
readonly traceId: string;
```

W3C trace context id (053).

### `Ctx.prototype.signal`

```ts
readonly signal: AbortSignal;
```

Aborted on client disconnect or timeout.

### `Ctx.prototype.set`

```ts
set<K extends string, V>(key: K, value: V): void;
```

Adds a typed value for the handlers that run after this one (section 6.5).

### `Ctx.prototype.get`

```ts
get<K extends keyof S>(key: K): S[K];
```

Behaviour as described; errors carry the stable codes of this specification.

### `Ctx.prototype.state`

```ts
readonly state: S;
```

The values set by middleware, typed.

### `Ctx.prototype.json`

```ts
json<T>(value: T, init?: ResponseInit): Response;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Ctx.prototype.text`

```ts
text(body: string, init?: ResponseInit): Response;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Ctx.prototype.html`

```ts
html(body: string, init?: ResponseInit): Response;
```

Use `rt:ui` to build HTML; this sends a string as is.

### `Ctx.prototype.redirect`

```ts
redirect(url: string | URL, status?: 301 | 302 | 303 | 307 | 308): Response;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Ctx.prototype.notFound`

```ts
notFound(): Response;
```

Renders the nearest `_error.tsx` or a plain 404.

### `Ctx.prototype.status`

```ts
status(code: i32, body?: string): Response;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Ctx.prototype.stream`

```ts
stream(source: ReadableStream<Uint8Array> | AsyncIterable<string | Bytes>, init?: ResponseInit): Response;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Ctx.prototype.file`

```ts
file(path: string, options?: { contentType?: string; download?: string }): Promise<Response>;
```

Sent with `sendfile` (002), with `ETag`, `Last-Modified` and range support.

### `Ctx.prototype.header`

```ts
header(name: string, value: string): void;
```

Adds a header to the eventual response.

### `Ctx.prototype.waitUntil`

```ts
waitUntil(p: Promise<unknown>): void;
```

Keeps work alive after the response, inside the request's time limit.

### `Cookies`

```ts
private constructor();
```

Behaviour as described; errors carry the stable codes of this specification.

### `Cookies.prototype.get`

```ts
get(name: string): string | undefined;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Cookies.prototype.getAll`

```ts
getAll(): [string, string][];
```

Behaviour as described; errors carry the stable codes of this specification.

### `Cookies.prototype.set`

```ts
set(name: string, value: string, options?: CookieOptions): void;
```

Defaults `Secure`, `HttpOnly`, `SameSite=Lax`, `Path=/` (principle VI).

### `Cookies.prototype.delete`

```ts
delete(name: string, options?: { path?: string; domain?: string }): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `parseCookie`

```ts
function parseCookie(header: string): [string, string][];
```

RFC 6265.

### `serializeCookie`

```ts
function serializeCookie(name: string, value: string, options?: CookieOptions): string;
```

Behaviour as described; errors carry the stable codes of this specification.

### `cors`

```ts
function cors(options?: { origin?: string | string[] | ((o: string) => boolean); methods?: string[]; headers?: string[]; exposeHeaders?: string[]; credentials?: boolean; maxAge?: Duration }): Middleware;
```

Answers preflight requests; no wildcard with credentials.

### `compress`

```ts
function compress(options?: { encodings?: ("br" | "gzip" | "zstd")[]; minSize?: i64; level?: i32 }): Middleware;
```

Negotiates `Accept-Encoding`; streams compression; precompressed assets are served as they are (045).

### `securityHeaders`

```ts
function securityHeaders(options?: SecurityHeaderOptions): Middleware;
```

On by default (056): `Strict-Transport-Security` with TLS, `X-Content-Type-Options`, `Referrer-Policy`, `Content-Security-Policy` with nonces for rt scripts, `Cross-Origin-Opener-Policy`, `X-Frame-Options`.

### `rateLimit`

```ts
function rateLimit(options: { limit: i32; window: Duration; key?: (ctx: Ctx) => string; backend?: "core" | RedisBackend }): Middleware;
```

Token bucket per key; `core` counts per core (limit divided by the core count), a Redis backend counts globally; 429 with `Retry-After`.

### `bodyLimit`

```ts
function bodyLimit(bytes: i64): Middleware;
```

Per-route override of D-035.

### `requestTimeout`

```ts
function requestTimeout(d: Duration): Middleware;
```

Per-route override of D-035.

### `serveDir`

```ts
function serveDir(dir: string, options?: { index?: string; immutable?: boolean; listing?: boolean }): Handler;
```

Static files with `sendfile`, `ETag`, ranges, no path traversal (`..` refused).

### `requestLog`

```ts
function requestLog(options?: { level?: LogLevel; skip?: (ctx: Ctx) => boolean }): Middleware;
```

One structured line per request (038) with method, route, status, duration, bytes and trace id.

### `HttpError`

```ts
class HttpError extends Error { constructor(status: i32, message?: string, options?: { expose?: boolean; headers?: HeadersInit; cause?: Error }); status: i32; expose: boolean; }
```

Thrown from a handler: becomes a response with its status; the message is shown only when `expose` (default for 4xx).

### `[[redirects]]`

```ts
[[redirects]]
source = "/blog/:slug"
destination = "/posts/:slug"
permanent = true
has = [{ type = "host", value = "old.example.com" }]
```

Compiled into the decision tree; `permanent` gives 308, otherwise 307.

### `[[rewrites]]`

```ts
[[rewrites]]
source = "/docs/:path*"
destination = "https://docs.example.com/:path*"
```

Internal rewrites change the matched route; external ones proxy with the HTTP client of 034 and stream the response.

### `[routing]`

```ts
[routing]
trailing_slash = "never"
base_path = "/app"
hosts = ["example.com", "api.example.com"]
```



### `host folders`

```ts
src/routes/(host=api.example.com)/…
```

Route groups bound to a host.

### `[limits.h2]`

```ts
[limits.h2] resets_per_second = 100; pings_per_second = 10; settings_per_second = 10; window_updates_per_second = 1000; hpack_table = "4KiB"
```

HTTP/2 abuse limits with their defaults.

### `decodeBody`

```ts
route option decodeBody: ("gzip" | "br" | "zstd")[]
```

Opt-in decoding of compressed request bodies, bounded by the decoded body limit.

### `[limits.multipart]`

```ts
[limits] multipart_parts = 100; multipart_files = 10; multipart_part = "1MiB"
```

Multipart limits.
