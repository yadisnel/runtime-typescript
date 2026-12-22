# Contract: `rt:http` client

Exports of `rt:http` for outgoing requests.

### `httpClient`

```ts
function httpClient(options?: ClientOptions): HttpClient;
```

A client with its own per-core connection pools: `baseUrl`, `headers`, `timeout` (default 30 s), `connectTimeout` (10 s), `maxConnectionsPerHost` (64 per core), `idleTimeout` (90 s), `http2` (`"auto"` by ALPN), `retry` (the options of `rt:timer` `retry`, applied only to idempotent methods), `proxy` (`HTTP_PROXY`, `HTTPS_PROXY`, `NO_PROXY` by default), `tls` options of 032, `jar` (a `CookieJar`), `followRedirects` (20).

### `HttpClient`

```ts
private constructor();
```

Behaviour as described; errors carry the stable codes of this specification.

### `HttpClient.prototype.request`

```ts
request(method: string, url: string | URL, init?: ClientRequestInit): Promise<Response>;
```

Returns a standard `Response` whose body streams from the socket.

### `HttpClient.prototype.get`

```ts
get(url: string | URL, init?: ClientRequestInit): Promise<Response>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `HttpClient.prototype.post`

```ts
post(url: string | URL, init?: ClientRequestInit): Promise<Response>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `HttpClient.prototype.put`

```ts
put(url: string | URL, init?: ClientRequestInit): Promise<Response>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `HttpClient.prototype.patch`

```ts
patch(url: string | URL, init?: ClientRequestInit): Promise<Response>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `HttpClient.prototype.delete`

```ts
delete(url: string | URL, init?: ClientRequestInit): Promise<Response>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `HttpClient.prototype.head`

```ts
head(url: string | URL, init?: ClientRequestInit): Promise<Response>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `HttpClient.prototype.getJson`

```ts
getJson<T>(url: string | URL, init?: ClientRequestInit): Promise<T>;
```

Validated through `json.parse<T>`; a non-2xx status throws `HttpClientError` with status and body text.

### `HttpClient.prototype.postJson`

```ts
postJson<B, T>(url: string | URL, body: B, init?: ClientRequestInit): Promise<T>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `HttpClient.prototype.stats`

```ts
stats(): { open: i32; idle: i32; requests: i64; reused: i64 };
```

This core's pool statistics.

### `HttpClient.prototype.close`

```ts
close(): Promise<void>;
```

Closes this core's idle connections.

### `CookieJar`

```ts
constructor();
```

Behaviour as described; errors carry the stable codes of this specification.

### `CookieJar.prototype.get`

```ts
get(url: string | URL): Cookie[];
```

Behaviour as described; errors carry the stable codes of this specification.

### `CookieJar.prototype.set`

```ts
set(url: string | URL, setCookie: string): void;
```

RFC 6265 storage rules, including domain and path matching and `Max-Age`.

### `CookieJar.prototype.clear`

```ts
clear(): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `CookieJar.prototype.toJSON`

```ts
toJSON(): object;
```

For persistence; restored with `CookieJar.fromJSON`.

### `CookieJar.fromJSON`

```ts
static fromJSON(data: object): CookieJar;
```

Behaviour as described; errors carry the stable codes of this specification.

### `HttpClientError`

```ts
class HttpClientError extends Error { status: i32; url: string; body: string; code: "ERR_HTTP_STATUS" }
```

Behaviour as described; errors carry the stable codes of this specification.

### `ClientRequestInit`

```ts
interface ClientRequestInit extends RequestInit { query?: HashMap<string, string | i64 | boolean> | URLSearchParams; json?: unknown; timeout?: Duration; signal?: AbortSignal }
```

`json` serializes with the generated encoder and sets the content type.

### `outbound policy`

```ts
ClientOptions.allowPrivate?: boolean; [http.client] allow = [CIDR…]; deny = [CIDR…]
```

Destination checks after resolution and on redirects; error `ERR_DESTINATION_BLOCKED`.

### `strictPolicy`

```ts
function strictPolicy(): OutboundPolicy;
```

HTTPS only, public addresses only, no redirects to other hosts: for webhooks and user-supplied URLs.
