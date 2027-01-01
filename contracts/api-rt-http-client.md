# Contract: `rt:http` client

Exports of `rt:http` for outgoing requests.

### `httpClient`

```ts
function httpClient(options?: ClientOptions): HttpClient;
```

A client with its own per-core connection pools: `baseUrl`, `headers`, `timeout` (default 30 s), `connectTimeout` (10 s), `maxConnectionsPerHost` (64 per core), `idleTimeout` (90 s), `http2` (`"auto"` by ALPN), `retry` (the options of `rt:timer` `retry`, applied only to idempotent methods), `proxy` (`HTTP_PROXY`, `HTTPS_PROXY`, `NO_PROXY` by default), `tls` options, `jar` (a `CookieJar`), `followRedirects` (20), `allowPrivate` and `policy` (an `OutboundPolicy`).

`timeout` is for the whole request, with its redirects, its retries and its body. `retry` has 3 attempts by default. A `Retry-After` in seconds or with a date replaces the wait of `retry`, and an answer whose wait passes `timeout` goes to the program as it is. With `followRedirects` 0 the program gets the redirect; one more redirect than the limit, or one to a URL that is not of HTTP or to a `Location` that is no URL, gives a `NetError` with the code `ERR_HTTP_REDIRECT`. The client reads at most 64 KiB of the body of a redirect, or of an answer after which it tries again, and closes the connection when there is more. `proxy: null` is for no proxy, also when the environment has one.

A request has `User-Agent: rt`, as those of `fetch` do, unless the program gives another one: there are services that refuse one
without it.

A proxy is `http://user:password@host:port` or `https://…`. Each variable may be in lower case, which goes first, or in upper case. `NO_PROXY` has names, which are also those of the names under them, names with a dot before them, which are only the ones under them, addresses, blocks as `10.0.0.0/8`, each name or address with a port or without it, and `*` for all. Requests to `localhost` and to loopback addresses go through no proxy.

### `HttpClient`

```ts
private constructor();
```

`http.client` makes it.

### `HttpClient.prototype.request`

```ts
request(method: string, url: string | URL, init?: ClientRequestInit): Promise<Response>;
```

Returns a standard `Response` whose body streams from the socket. The promise resolves when the headers have come, and
`timeout` and `signal` also end the body, whose reader gets the error. The connection takes another request once the body
has been read. A program that does not want the body calls `answer.body?.cancel()`, which closes the connection.

A URL of a scheme other than `http` and `https` is a `TypeError`. A `host` among the headers takes the place of the one of
the URL, and does not go to another origin after a redirect.

### `HttpClient.prototype.get`

```ts
get(url: string | URL, init?: ClientRequestInit): Promise<Response>;
```

`request` with the method `GET`. A `json` or a `body` in `init` is a `TypeError`.

### `HttpClient.prototype.post`

```ts
post(url: string | URL, init?: ClientRequestInit): Promise<Response>;
```

`request` with the method `POST`.

### `HttpClient.prototype.put`

```ts
put(url: string | URL, init?: ClientRequestInit): Promise<Response>;
```

`request` with the method `PUT`.

### `HttpClient.prototype.patch`

```ts
patch(url: string | URL, init?: ClientRequestInit): Promise<Response>;
```

`request` with the method `PATCH`.

### `HttpClient.prototype.delete`

```ts
delete(url: string | URL, init?: ClientRequestInit): Promise<Response>;
```

`request` with the method `DELETE`.

### `HttpClient.prototype.head`

```ts
head(url: string | URL, init?: ClientRequestInit): Promise<Response>;
```

`request` with the method `HEAD`. The answer has no body, and `json` or `body` in `init` is a `TypeError`.

### `HttpClient.prototype.getJson`

```ts
getJson<T>(url: string | URL, init?: ClientRequestInit): Promise<T>;
```

Validated through `json.parse<T>`; a non-2xx status throws `HttpClientError` with status and body text.

### `HttpClient.prototype.postJson`

```ts
postJson<B, T>(url: string | URL, body: B, init?: ClientRequestInit): Promise<T>;
```

Sends `body` as JSON in a POST, with the type `application/json` unless `init.headers` has another. The answer is that of
`getJson`.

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

### `Cookie`

```ts
interface Cookie { readonly name: string; readonly value: string; readonly domain: string; readonly hostOnly: boolean; readonly path: string; readonly secure: boolean; readonly httpOnly: boolean; readonly expires?: number }
```

A cookie of a `CookieJar`. `domain` has no dot before it, `hostOnly` says that the server named no domain, and `expires` is in milliseconds since 1970; without it the cookie ends with the jar.

### `CookieJar`

```ts
constructor();
```

An empty jar.

### `CookieJar.prototype.get`

```ts
get(url: string | URL): Cookie[];
```

The cookies that a request to `url` sends: the ones of the longest path first, and then the oldest.

### `CookieJar.prototype.set`

```ts
set(url: string | URL, setCookie: string): void;
```

RFC 6265 storage rules, including domain and path matching and `Max-Age`. A cookie that the rules refuse is passed over without an error. The jar refuses also a `Domain` without a dot, such as `com`, a `Secure` cookie that came over plain HTTP from another machine, and a name with the prefix `__Host-` or `__Secure-` that does not keep its promise. A cookie that came over plain HTTP from another machine does not take the place of a `Secure` one with its name, nor goes beside it in a path of it. The jar has no list of public suffixes: it takes a cookie for `co.uk`, so use one jar for each group of hosts that trust each other. It keeps 50 cookies of a domain and 3,000 in all. The oldest one leaves first, and a `Secure` one only when there is no other.

### `CookieJar.prototype.clear`

```ts
clear(): void;
```

Takes out every cookie.

### `CookieJar.prototype.toJSON`

```ts
toJSON(): CookieJarData;
```

For persistence; restored with `CookieJar.fromJSON`.

### `CookieJarData`

```ts
interface CookieJarData { readonly cookies: readonly Cookie[] }
```

The cookies that have not ended, with the oldest first.

### `CookieJar.fromJSON`

```ts
static fromJSON(data: CookieJarData): CookieJar;
```

A jar with the cookies that `toJSON` gave.

### `HttpClientError`

```ts
class HttpClientError extends Error { status: i32; url: string; body: string; code: "ERR_HTTP_STATUS" }
```

What `getJson` and `postJson` throw for an answer without a status of success. It has the status, the URL that answered and
the text of the body.

### `ClientRequestInit`

```ts
interface ClientRequestInit extends RequestInit { query?: HashMap<string, string | i64 | boolean> | URLSearchParams; json?: unknown; timeout?: Duration; signal?: AbortSignal }
```

`body` takes what the global `fetch` takes, and `Bytes`. A stream is read before the request goes, within its `timeout`, so that a
retry and a redirect can send it again.

`json` serializes with the generated encoder and sets the content type. `signal` ends the request with its reason, also
between two attempts and while the body comes, and its connection closes.

### `outbound policy`

```ts
ClientOptions.allowPrivate?: boolean; [http.client] allow = [CIDR…]; deny = [CIDR…]
```

Destination checks after resolution and on redirects; error `ERR_DESTINATION_BLOCKED`. The address that is checked is the one that the connection uses. `allow` of `rt.toml` is for `fetch` and for the clients without a `policy`, and its `deny` for all of them. `deny` goes before `allow` and `allowPrivate`. The IPv4 address inside an IPv6 one, also behind the translator `64:ff9b::/96`, is the one that counts. A request through a proxy leaves the lookup of the name to the proxy, so the client checks only a host that is an address.

### `strictPolicy`

```ts
function strictPolicy(): OutboundPolicy;
```

For the option `policy` of a client. HTTPS only, public addresses only, no redirects to other hosts: for webhooks and user-supplied URLs.

### `OutboundPolicy`

```ts
interface OutboundPolicy { readonly allowPrivate: boolean; readonly allow: readonly string[]; readonly deny: readonly string[]; readonly strict: boolean }
```

`allow` and `deny` are blocks of addresses, as `10.0.0.0/8`. `strict` is for HTTPS only and for no redirect to another host.
