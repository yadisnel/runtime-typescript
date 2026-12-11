# Contract: `Request`, `Response` and `Headers`

Extends the M0 subset of 014 without changing it.

### `Request`

```ts
constructor(input: string | URL | Request, init?: RequestInit);
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Request.prototype.method`

```ts
readonly method: string;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Request.prototype.url`

```ts
readonly url: string;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Request.prototype.headers`

```ts
readonly headers: Headers;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Request.prototype.body`

```ts
readonly body: ReadableStream<Uint8Array> | null;
```

Server requests stream the body from the socket without buffering.

### `Request.prototype.bodyUsed`

```ts
readonly bodyUsed: boolean;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Request.prototype.signal`

```ts
readonly signal: AbortSignal;
```

Aborted when the client disconnects or the request times out.

### `Request.prototype.redirect`

```ts
readonly redirect: "follow" | "error" | "manual";
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Request.prototype.keepalive`

```ts
readonly keepalive: boolean;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Request.prototype.arrayBuffer`

```ts
arrayBuffer(): Promise<ArrayBuffer>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Request.prototype.bytes`

```ts
bytes(): Promise<Uint8Array>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Request.prototype.blob`

```ts
blob(): Promise<Blob>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Request.prototype.formData`

```ts
formData(): Promise<FormData>;
```

`multipart/form-data` and `application/x-www-form-urlencoded`, within the body limit.

### `Request.prototype.json`

```ts
json(): Promise<unknown>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Request.prototype.text`

```ts
text(): Promise<string>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Request.prototype.clone`

```ts
clone(): Request;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Response`

```ts
constructor(body?: BodyInit | null, init?: ResponseInit);
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Response.json`

```ts
static json<T>(data: T, init?: ResponseInit): Response;
```

Serializer generated for `T` (026).

### `Response.redirect`

```ts
static redirect(url: string | URL, status?: 301 | 302 | 303 | 307 | 308): Response;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Response.error`

```ts
static error(): Response;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Response.prototype.status`

```ts
readonly status: i32;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Response.prototype.statusText`

```ts
readonly statusText: string;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Response.prototype.ok`

```ts
readonly ok: boolean;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Response.prototype.headers`

```ts
readonly headers: Headers;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Response.prototype.body`

```ts
readonly body: ReadableStream<Uint8Array> | null;
```

Written to the socket in streaming as it is produced.

### `Response.prototype.bodyUsed`

```ts
readonly bodyUsed: boolean;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Response.prototype.redirected`

```ts
readonly redirected: boolean;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Response.prototype.type`

```ts
readonly type: ResponseType;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Response.prototype.url`

```ts
readonly url: string;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Response.prototype.arrayBuffer`

```ts
arrayBuffer(): Promise<ArrayBuffer>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Response.prototype.bytes`

```ts
bytes(): Promise<Uint8Array>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Response.prototype.blob`

```ts
blob(): Promise<Blob>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Response.prototype.formData`

```ts
formData(): Promise<FormData>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Response.prototype.json`

```ts
json(): Promise<unknown>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Response.prototype.text`

```ts
text(): Promise<string>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Response.prototype.clone`

```ts
clone(): Response;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Headers`

```ts
constructor(init?: HeadersInit);
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Headers.prototype.append`

```ts
append(name: string, value: string): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Headers.prototype.delete`

```ts
delete(name: string): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Headers.prototype.get`

```ts
get(name: string): string | null;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Headers.prototype.getSetCookie`

```ts
getSetCookie(): string[];
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Headers.prototype.has`

```ts
has(name: string): boolean;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Headers.prototype.set`

```ts
set(name: string, value: string): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Headers.prototype.forEach`

```ts
forEach(f: (value: string, name: string, h: Headers) => void): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Headers.prototype.entries`

```ts
entries(): HeadersIterator<[string, string]>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Headers.prototype.keys`

```ts
keys(): HeadersIterator<string>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `Headers.prototype.values`

```ts
values(): HeadersIterator<string>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.
