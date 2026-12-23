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

### `Ctx.of`

```ts
static of<P extends object>(req: Request, params: P): Ctx<P>;
```

The context of a request that no server has received, with which a test calls a handler. The server makes the one of each
request that it gives to the program.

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

Adds a header to the answer of the request, whatever `Response` the handler gives. A `Content-Type` takes the place of the
one of the response.

### `Ctx.prototype.answered`

```ts
answered(response: Response): Headers;
```

The headers that the client gets with `response`: its own, those of `header` and the cookies. `response` does not change,
so a handler may answer many requests with the same one.

### `Ctx.prototype.waitUntil`

```ts
waitUntil(p: Promise<unknown>): void;
```

Keeps work alive after the response, inside the request's time limit.

### `Cookies`

```ts
private constructor();
```

The cookies of a request, and those of its answer. What is set or deleted is read at once.

### `Cookies.of`

```ts
static of(request: Headers, answer: Headers): Cookies;
```

The cookies of a request with the headers `request`. What is set goes to the headers `answer`. `ctx.cookies` is the one of
its request.

### `Cookies.prototype.get`

```ts
get(name: string): string | undefined;
```

The value of the first one with that name.

### `Cookies.prototype.getAll`

```ts
getAll(): [string, string][];
```

A copy of all of them, in the order of the request; those that are set go at the end.

### `Cookies.prototype.set`

```ts
set(name: string, value: string, options?: CookieOptions): void;
```

Defaults `Secure`, `HttpOnly`, `SameSite=Lax`, `Path=/` (principle VI). The one set before with the same name, path and domain is
replaced. It refuses what `serializeCookie` does.

### `Cookies.prototype.delete`

```ts
delete(name: string, options?: { path?: string; domain?: string }): void;
```

The answer tells the browser to delete the one it keeps with that path and that domain.

### `parseCookie`

```ts
function parseCookie(header: string): [string, string][];
```

The names and the values of a `Cookie`, in order (RFC 6265). A value goes without its quotes, and decoded when
`decodeURIComponent` can read it. What has no `=` or no name is left out.

### `serializeCookie`

```ts
function serializeCookie(name: string, value: string, options?: CookieOptions): string;
```

The value of a `Set-Cookie`. A value with a sign that no cookie has goes as `encodeURIComponent` writes it. It throws a
`TypeError` with the code `ERR_COOKIE` for a name that is no token, an attribute with a control character or a `;`, an
invalid date, and a cookie that browsers refuse: `sameSite: "none"` or `partitioned` without `secure`, or a name with the
prefix `__Secure-` or `__Host-` that does not keep what the prefix says.

### `CookieOptions`

```ts
interface CookieOptions {
  domain?: string;
  path?: string;
  expires?: Date;
  maxAge?: Duration;
  secure?: boolean;
  httpOnly?: boolean;
  sameSite?: "strict" | "lax" | "none";
  partitioned?: boolean;
}
```

The attributes of a cookie. `path` is `/` by default, `sameSite` is `lax`, and `secure` and `httpOnly` are `true`.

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
class HttpError extends Error { constructor(status: i32, message?: string, options?: { expose?: boolean; headers?: HeadersInit; cause?: Error }); status: i32; expose: boolean; headers: Headers; }
```

Thrown from a handler: becomes a response with its status and its headers, whose body is a problem document (RFC 9457).
The message is its `detail` only when `expose` (default for 4xx). One of 500 or more goes to the log with its stack. A
status outside 400 to 599 throws `RangeError` `ERR_HTTP_STATUS`. Its `code` is `ERR_HTTP`.

### `[[redirects]]`

```ts
[[redirects]]
source = "/blog/:slug"
destination = "/posts/:slug"
permanent = true
has = [{ type = "host", value = "old.example.com" }]
```

The first rule that fits is followed, in the order of `rt.toml`; `permanent` gives 308, otherwise 307. A parameter `:name`
takes a segment, and `:name*`, at the end, the rest of the path. Each condition of `has` has a `type`: `host` with its
`value`, or `header`, `cookie` or `query` with a `key` and an optional `value`. The query of the request goes to the
destination after its own. A destination that is a path never leads to another host, whatever the parameters hold.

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

With `trailing_slash = "never"`, `/about/` goes with 308 to `/about`; with `"always"`, the contrary, except for a last
segment with a dot. Without the key both are served. The application is under `base_path`: the program sees the paths
without it, and what is outside gets a 404.

### `host folders`

```ts
src/routes/(host=api.example.com)/…
```

Route groups bound to a host.

### `[limits]`

```ts
[limits] body = "1MiB"; headers = "64KiB"; header_count = 100; h2_streams = 100; header_timeout = "5s"; idle_timeout = "75s"; request_timeout = "30s"
```

The limits of D-035 with their defaults. A request whose program does not answer in `request_timeout`, counted from when
the request is whole, gets the status 504; what the program answers later goes to nobody.

### `[limits.h2]`

```ts
[limits.h2] resets_per_second = 100; pings_per_second = 10; settings_per_second = 10; window_updates_per_second = 1000; other_frames_per_second = 100; hpack_table = "4KiB"
```

HTTP/2 abuse limits with their defaults. A client has a second of each kind and gets it back as the time passes. The
resets are those of the client and those that its errors make the server send. Each frame of data that the server sends
gives the client two `WINDOW_UPDATE` that do not count. The other frames are `PRIORITY`, `PRIORITY_UPDATE`, `GOAWAY`, those of
unknown types and `DATA` without data or end.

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
