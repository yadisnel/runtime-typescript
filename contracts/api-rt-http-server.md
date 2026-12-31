# Contract: `rt:http` server

Exports of `rt:http` for serving. [Server functions](api-server-functions.md) have `query`, `action`, `stream` and `task`.

### `serve`

```ts
function serve(app: FetchApp, options?: ServeOptions): Server;
```

Starts a server of `app` in this core. Every core runs the same modules, so a call at the top level of one starts it
in all of them. A program may have several servers, also beside the default export of `src/main.ts`, which needs no
`serve`. Each one listens when `serve` returns and answers once the modules of its core have run, with a 503 until the
hooks of `onStart` end. The process goes on while one is open.

What the options do not give is as `rt.toml` says, `PORT` included:

| Option | Value |
| --- | --- |
| `port` | an `i32` from 0 to 65535; with 0 the system chooses one, the same for every core |
| `hostname` | the IP address where it listens |
| `tls` | the certificate, from `tls.serverConfig` of `rt:net`; `http2` says its protocols, and not its `alpn` |
| `http2` | `true` (the default) lets the clients choose HTTP/2 in TLS, and `"h2c"` also takes it in plain text |
| `limits` | `body`, `headers`, `headerCount`, `headerTimeout`, `idleTimeout` and `requestTimeout`, as those of `[limits]` |
| `trustProxy` | the blocks of addresses whose `X-Forwarded-*` and `Forwarded` headers count |

The limits of the parts of a form are those of `rt.toml` for all the servers. A port that is none throws a `RangeError` with
the code `ERR_SOCKET_BAD_PORT`, and another option that is wrong a `TypeError` with the code `ERR_SERVE_OPTIONS`. A server
that cannot listen throws the `NetError` of `rt:net`, with the code `EADDRINUSE` when another server of the program has the
address.

### `Server.prototype.port`

```ts
readonly port: i32;
```

Where it listens. With the option `port: 0` it is the port that the system chose.

### `Server.prototype.stop`

```ts
stop(options?: StopOptions): Promise<void>;
```

Takes no more connections in this core and waits for the requests under way as long as `drain`, a `Duration`, or
`shutdown.drain` says. Then it closes the connections that are left. Each core stops its own server. The calls after
the first wait for the same end.

### `FetchApp`

```ts
interface FetchApp { fetch(req: Request, ctx: Ctx): Promise<Response> | Response }
```

What answers the requests: the application of `serve` and of the default export of `src/main.ts`.

### `route`

```ts
function route<T extends object | string>(pattern: T extends string ? T : string, handlers: MethodHandlers<ParamsOf<T>>): RouteDef;
```

A route for an application that does not use `src/routes/`; the pattern syntax is that of the route mapping
(`/users/:id`, `/files/*path`). `ctx.params` has the types of the pattern: a `string` for `:id` and a `string[]` for `*path`.
`route<{ id: i64 }>("/users/:id", …)` gives them others. `GET` answers a `HEAD` when there is no other. A pattern that
is wrong is the error `route::pattern` when it is a literal, and otherwise a `TypeError` with the code
`ERR_ROUTE_PATTERN`.

### `router`

```ts
function router(routes: readonly RouteDef[], options?: RouterOptions): Router;
```

The application of some routes, which each core puts in a decision tree when it calls `router`. A segment of text goes
before a parameter, and a parameter before a catch-all. Two routes for the same paths are the error `route::duplicate`
when the array and the patterns are literals, and otherwise a `TypeError` with the code `ERR_ROUTE_DUPLICATE`.

`middleware` goes around every answer, `notFound` answers the paths without a route, and `onError` the requests whose
handler throws and those that the router refuses.

### `middleware`

```ts
function middleware<In extends object = object, Out extends object = object>(f: (ctx: Ctx<object, In, Out>, next: () => Promise<Response>) => Promise<Response> | Response): Middleware<In, Out>;
```

A step around the handlers of a folder (`contracts/router.md`). It reads the state `In` that the steps before it have set,
and sets every key of `Out` before it calls `next`. The handlers and the steps inside have the type of both. A second call
of `next`, and one without a key that `Out` has and is not optional, throw a `TypeError`.

### `Ctx`

```ts
private constructor();
```

The server makes the context of each request.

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

The request. In a page that is made once for every client, reading it is an error.

### `Ctx.prototype.url`

```ts
readonly url: URL;
```

Parsed once.

### `Ctx.prototype.method`

```ts
readonly method: string;
```

The method of the request.

### `Ctx.prototype.params`

```ts
readonly params: P;
```

Route parameters converted to the declared types (`i64`, `string`, unions of literals) and validated; a mismatch answers 404 for path parameters.

### `Ctx.prototype.query`

```ts
query<Q>(): Q;
```

The query string decoded into `Q` with the validator; invalid input answers 400 with the problem list.

### `Ctx.prototype.body`

```ts
body<B>(): Promise<B>;
```

Decodes JSON, form or multipart bodies into `B` by content type with validation; 415 for other types, 413 over the limit, 400 on validation errors. Of a multipart body it has the fields that are not files, which are in
`ctx.req.formData()`.

### `Ctx.prototype.headers`

```ts
readonly headers: Headers;
```

The headers of the request.

### `Ctx.prototype.cookies`

```ts
readonly cookies: Cookies;
```

The cookies of the request, and the way to set those of the answer.

### `Ctx.prototype.ip`

```ts
readonly ip: string;
```

The address of the client. When the connection comes from a block of `[server] trust_proxy`, it is the last address of
`X-Forwarded-For`, or of `Forwarded` (RFC 7239), that is of no trusted proxy: what is before it, the client may have
written. When both headers come and they lead to different addresses, it is the one of the connection. The scheme and the
host of `ctx.url` come from the same proxies (`X-Forwarded-Proto`, `X-Forwarded-Host`), so a proxy that you trust must
write these headers itself. A context of `Ctx.of` has an empty text.

### `Ctx.prototype.traceId`

```ts
readonly traceId: string;
```

The id of the trace that the request belongs to, 32 hexadecimal digits. It is the one of the header `traceparent`, or a
new one when the header is not there or is malformed. The line of the request in the log has the same one. A context of
`Ctx.of` has an empty text.

### `Ctx.prototype.signal`

```ts
readonly signal: AbortSignal;
```

Aborted when the client leaves before its answer, with an `AbortError`, and when the program is late, with a `TimeoutError`.
A client of HTTP/1.1 that closes its side has left, and gets its answer all the same if it still reads. The code of the request goes on: it stops what it no longer needs. In a context of `Ctx.of` nothing aborts it.

The operations of `rt:sql`, `rt:redis` and `rt:nats` that run at that moment stop too, and throw the same error. Those that start
later run, so that a transaction can go back. SQLite ends what it does first.

### `Ctx.prototype.set`

```ts
set<K extends keyof A & string>(key: K, value: A[K]): void;
```

Adds a value to the state for what runs after this step. `A` is the `Out` of its middleware, so a handler, which has
nothing after it, has no key to set.

### `Ctx.prototype.get`

```ts
get<K extends keyof S>(key: K): S[K];
```

The value that a middleware before this step gave to `key` with `set`.

### `Ctx.prototype.state`

```ts
readonly state: S;
```

The values set by middleware, typed.

### `Ctx.prototype.json`

```ts
json<T>(value: T, init?: ResponseInit): Response;
```

An answer with the JSON of `value` and the type `application/json`, unless `init` has another. A value without a form in
JSON is a `TypeError`.

### `Ctx.prototype.text`

```ts
text(body: string, init?: ResponseInit): Response;
```

The same with the text `body` and the type `text/plain; charset=utf-8`.

### `Ctx.prototype.html`

```ts
html(body: string, init?: ResponseInit): Response;
```

Use `rt:ui` to build HTML; this sends a string as is.

### `Ctx.prototype.redirect`

```ts
redirect(
  url: string | URL,
  status?: 301 | 302 | 303 | 307 | 308,
  options?: { readonly hosts?: readonly string[] },
): Response;
```

Sends the client to `url`, which is relative to that of the request; `status` is 302 by default. The host of `url` is
that of the request or one of `hosts`. Any other host, and any scheme besides `http` and `https`, throws a `TypeError`
with the code `ERR_REDIRECT_HOST`: an address that comes from the request, such as the page to go back to after signing
in, does not take the user to another site.

### `Ctx.prototype.notFound`

```ts
notFound(): Response;
```

Renders the nearest `_error.tsx` or a plain 404.

### `Ctx.prototype.status`

```ts
status(code: i32, body?: string): Response;
```

An answer with the status `code`, and with `body` as plain text when it is given.

### `Ctx.prototype.stream`

```ts
stream(source: ReadableStream<Uint8Array> | AsyncIterable<string | Bytes>, init?: ResponseInit): Response;
```

An answer whose body goes to the client as `source` gives it; a text goes in UTF-8. The answer has no `Content-Type`
unless `init` gives one. The same happens to any `Response` whose body is a `ReadableStream<Uint8Array>`,
the only stream that is a body (JD-104).

- The server asks `source` for a chunk when the client has taken the one before, so a slow client makes `source` wait.
- The time of the request (`limits.request_timeout`) counts up to the answer, and not while its body goes. A client that
  takes nothing for `limits.idle_timeout` loses the connection.
- When the client leaves, `ctx.signal` is aborted and `source` is cancelled: the `finally` of a generator runs.
- An error of `source` goes to the log. The status has gone already, so the client sees a body that is cut: without its
  last chunk in HTTP/1.1, and with a reset stream in HTTP/2.
- The answer to a `HEAD` has the headers, and `source` is cancelled without being read.

### `Ctx.prototype.file`

```ts
file(path: string, options?: { contentType?: string; download?: string }): Promise<Response>;
```

The file at `path`, which `sendfile` sends. The answer has its `ETag`, its `Last-Modified` and its `Content-Type`,
which is that of its extension unless `contentType` gives another. With `download` the browser saves the file with that
name instead of showing it.

The server reads the conditions and the range of the request (RFC 9110, sections 13 and 14) when the status of the
answer is 200: the client gets a 304 when it has the file already, a 206 with the part that it asks for, a 412 or a 416.
A request for several ranges gets the whole file. The tag of a file that changed less than two seconds ago is a weak one,
since other bytes may still come with the same date.

The promise is rejected with the `FsError` of `rt:fs` when the file does not open: `ENOENT` when there is none,
`EISDIR` for a folder and `EINVAL` for a pipe or a device. `path` is not checked: a handler that takes it from the request
uses `serveDir`.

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

### `Ctx.prototype.cspNonce`

```ts
readonly cspNonce: string;
```

The nonce that `Content-Security-Policy` allows for the scripts and the styles of this answer: 16 random bytes in base64url, the
same ones for the whole request. It is empty in a `Ctx` made with `Ctx.of`. A page with a nonce must not be kept for another
request.

### `Ctx.prototype.waitUntil`

```ts
waitUntil(p: Promise<unknown>): void;
```

Keeps the request alive until `p` ends, after its answer has gone to the client. It ends at the time limit of the request,
which aborts `ctx.signal` and stops the operations of `rt:net`, `rt:fs` and the like that are left; a timer goes on. An error of `p` goes to the log.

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

Lets the pages of other origins read the answers of its folder, and answers their preflight requests with 204, without the
handler. An origin is written as a browser sends it, without a path or a `/` at its end; another text throws a `TypeError`,
and so does `credentials` without an `origin`. Without `headers`, a page may send the ones that it asks for.

### `compress`

```ts
function compress(options?: { encodings?: ("br" | "gzip" | "zstd")[]; minSize?: i64; level?: i32 }): Middleware;
```

Encodes the body of the answers whose `Content-Type` is of text, JSON, XML, SVG, WebAssembly or a font that is not
compressed. An asset of the build is already compressed and is served as it is.

- The client gets the coding that its `Accept-Encoding` wants most, and between two that it wants the same, the first one
  of `encodings`: brotli, gzip and zstd by default. Without any that it takes, the body goes as it is. Every answer that
  may be encoded has `Vary: accept-encoding`.
- `minSize` is 1,024 bytes by default: a shorter body goes as it is, and so does one that does not get shorter. `level` goes
  from 1, the fastest, to 9, and is 6 by default; zstd has only one. Another level throws a `RangeError`.
- An answer with a `Content-Encoding`, with `Cache-Control: no-transform` or with a part of a file stays as it is.
- A body of more than 64 KiB, a file and a stream go in chunks. The client gets each chunk of a stream of the program when
  it comes, which is what an answer of events needs.
- An `ETag` becomes a weak one, since the bytes are others. A request for a part of a file gets it without encoding.

### `securityHeaders`

```ts
function securityHeaders(options: SecurityHeaderOptions): Middleware;
```

Every answer of the server has these headers, also a redirect of `rt.toml`, an error and a 404:

| Header | Value |
| --- | --- |
| `X-Content-Type-Options` | `nosniff` |
| `Referrer-Policy` | `strict-origin-when-cross-origin` |
| `Cross-Origin-Opener-Policy` | `same-origin` |
| `X-Frame-Options` | `SAMEORIGIN` |
| `Strict-Transport-Security` | `max-age=31536000`, only to a client that came through TLS |
| `Content-Security-Policy` | the policy of the page |

`[security]` in `rt.toml` changes them for the project, and `securityHeaders` for the answers of a folder. A header that a
handler writes itself comes before both. One without a value does not go to the client, so a handler that answers with an
empty `X-Frame-Options` has none.

`Content-Security-Policy` has the nonce of the request only when the program has read `ctx.cspNonce`. `{nonce}` stands for it
in any policy. The `frame-ancestors` of the policy of the server say the same as the `X-Frame-Options` of the answer.

### `SecurityHeaderOptions`

```ts
interface SecurityHeaderOptions {
  csp?: string | false;
  hsts?: Duration | false;
  frame?: "deny" | "sameorigin" | false;
  referrerPolicy?: string | false;
  openerPolicy?: string | false;
}
```

What `securityHeaders` changes. An option that is not there leaves its header as the project sets it, and `false` takes the
header out. A value that no header can have throws a `TypeError` when the middleware is made.

### `rateLimit`

```ts
function rateLimit(options: { limit: i32; window: Duration; key?: (ctx: Ctx) => string; backend?: "core" | RedisBackend }): Middleware;
```

Token bucket per key. A client begins with `limit` requests and gets them back at `limit` in each `window`; one without any
gets a 429 with `Retry-After`. Without `key`, a client is its address, and for IPv6 the network of 64 bits of the address, all of
which a person has. `core` counts on each core, which lets through its part, `limit` divided by the number of cores, and never
less than one request; it remembers the last 100 000 clients. A Redis backend counts for all the cores and processes. A
`limit` or a `window` that is not more than zero throws a `RangeError`.

### `bodyLimit`

```ts
function bodyLimit(bytes: i64): Middleware;
```

The most bytes that the body of a request of a folder has, in place of `limits.body`. It may be more, and the limit of the
folder nearest to the handler counts. A longer body gets a 413. The server reads a body longer than `limits.body` once the
middleware of the route has let the request pass, just before its handler, so a middleware that reads it gets the 413. A
client that sends `Expect: 100-continue` hears then that it may send it. The time of the request counts from when its body is
whole. A limit that is not more than zero throws a `RangeError`.

An answer that comes before the whole body closes a connection of HTTP/1.1. The server then reads for up to two seconds what
the client still sends, so that the client gets the answer (RFC 9112, section 9.6).

### `requestTimeout`

```ts
function requestTimeout(d: Duration): Middleware;
```

The time that the requests of a folder have, counted from when each one is whole, in place of `limits.request_timeout`. It
may be longer. One that is not more than zero throws a `RangeError`.

### `serveDir`

```ts
function serveDir(dir: string, options?: { index?: string; immutable?: boolean; listing?: boolean }): Handler;
```

Gives the files of `dir` as `ctx.file` does. In a route that ends in `[...name]`, the path of the file inside `dir` is
that last parameter, and in any other handler it is the path of the URL. `dir` starts from the working folder.

- A path with a part that is `..`, starts with a dot, or has a `\` or a NUL gets a 404, and so does a file that is not
  there or that the program may not read. A symbolic link inside `dir` is followed.
- A folder gives its file `index`, which is `index.html` by default. Without that file it gets a 404, or a page with the
  names of what it has when `listing` is `true`.
- `immutable` says that the file at a path never changes: the answer has
  `Cache-Control: public, max-age=31536000, immutable`. Without it, it has `no-cache`: the browser keeps the file and asks
  each time whether it is the same.
- A request that is not a `GET` or a `HEAD` gets a 405.

### `requestLog`

```ts
function requestLog(options?: { level?: LogLevel; skip?: (ctx: Ctx) => boolean }): Middleware;
```

Every request leaves a line in the log when its answer has ended, also one that the program does not see, as that of an
asset or of a redirect. It is an entry of the module `rt:http` at the level `info`, with the message `request` and these
fields:

- `trace_id`: that of `ctx.traceId`.
- `method`, and `route` with the pattern of the route, such as `/users/:id`. A request without a route has `path`, without
  its query. A path may have what is of one person, so a request with a route does not have it.
- `status`: that of the answer. It is 499 when the client leaves before the answer, as nginx writes it, also when the time of the request ends later.
  The error that tells the program so is written nowhere.
- `duration_ms`: the milliseconds from when the server has the request to the end of its answer.
- `bytes`: those of the body that the server has sent.

`requests = false` in the table `[log]` of `rt.toml` turns the lines off. `RT_LOG`, `log.level`, `log.format`, `log.redact` and
`configureLog` do with them what they do with the entries of the program: `rt:http=off` leaves none, and `sample` writes a
part of them.

In a `middleware.ts`, `requestLog()` gives the requests of its folder their line where the project has turned them off.
`level` is the level of those lines, and a request for which `skip` gives `true` has none.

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

Internal rewrites change the matched route; external ones proxy with the HTTP client and stream the response.

The destination of an external one is a URL of `http` or `https` with a host, an optional port and no user, and its host
has no parameters. The project wrote it, so it may be a private address, unless `http.client.deny` has it.

- The parameters go in the form of a URL, so none of them changes the host, begins a query or adds a parameter to one. A
  value with a segment that a server may read as `.` or `..`, also as `%2e` or after a `%2F`, gets a `400`.
- The body goes on as it comes, up to `limits.body`, and so does the answer. The other server has `limits.request_timeout`
  to begin its answer, without the time that the client takes to send the body.
- The fields of a connection end at each side: `Connection` and those that it names, `Keep-Alive`, `Proxy-*`, `TE`,
  `Trailer`, `Transfer-Encoding` and `Upgrade`, so no WebSocket goes through a rewrite. `Host` is that of the destination.
  `X-Forwarded-For`, `X-Forwarded-Proto` and `X-Forwarded-Host` say the client, the scheme and the host of the request as
  `ctx` would have them: what came in `Forwarded` and `X-Forwarded-*` counts only from a proxy of `server.trust_proxy`, and
  does not go on as it was.
- A redirect of the other server goes to the client.
- The answer gets the headers of `[security]` that it does not have, as those of the program, except the usual
  `Content-Security-Policy`: the pages of another server may load what that one does not allow. A policy that the project
  writes in `security.csp` goes to the answers of the other server that have none.
- The client gets a `502` when the other server does not answer or breaks the protocol, and a `504` when it is late. An
  answer that breaks after it has begun is cut.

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

The routes of one host, which is the one of `ctx.url` without its port. A request finds the routes of its host first, and
then those outside the folders of hosts, which are for any host. Two hosts may serve the same path. The folder is directly
in `src/routes`, its host is written as in a URL (in lower case, without a port) and it is in `[routing] hosts`: anything
else does not compile (`route::host`).

### `[limits]`

```ts
[limits] body = "1MiB"; headers = "64KiB"; header_count = 100; h2_streams = 100; header_timeout = "5s"; idle_timeout = "75s"; request_timeout = "30s"
```

The limits with their defaults. A request whose program does not answer in `request_timeout`, counted from when
the request is whole, gets the status 504; what the program answers later goes to nobody.

A connection of HTTP/1.1 runs 16 requests at once. The ones behind them wait inside, and each starts when one of those
has its whole answer and its turn to go. None starts either while 1 MiB of answers waits for the client, counting the ones
that are ready and wait for the one before them. So a client that does not read leaves in memory at most 1 MiB, the
answer that is being written and 16 more.

### `[limits.h2]`

```ts
[limits.h2] resets_per_second = 100; pings_per_second = 10; settings_per_second = 10; window_updates_per_second = 1000; other_frames_per_second = 100; hpack_table = "4KiB"
```

HTTP/2 abuse limits with their defaults. A client has a second of each kind and gets it back as the time passes. The
resets are those of the client, those that its errors cause and each list of fields that gets a `431`. A frame of data of the
server gives the client two `WINDOW_UPDATE` that do not count. The others are `PRIORITY`, `PRIORITY_UPDATE`, `GOAWAY`,
unknown types and `DATA` without data or end.

### `decodeBody`

```ts
function decodeBody(codings: readonly ("gzip" | "br" | "zstd")[]): Middleware;
```

The compressed bodies that the requests of a folder have. The handlers read them decoded, and the request has no
`Content-Encoding` nor `Content-Length` then. Decoding stops at the limit of the body, `limits.body` or that of `bodyLimit`,
which counts the decoded bytes, with a 413. The folder nearest to the handler counts. Without this middleware, for a coding
that is not one of `codings` and for a body with two, the client gets a 415 whose `Accept-Encoding` says what it may send. A
body that is not in its coding gets a 400. A middleware reads the body as it came.

### `[limits.multipart]`

```ts
[limits] multipart_parts = 100; multipart_files = 10; multipart_part = "1MiB"
```

How many parts a multipart body has, how many of them are files, and how long each one is: by default, up to `limits.body`.
`formData` and `ctx.body` of a request throw an `HttpError` with the status 413 for a form with more.
