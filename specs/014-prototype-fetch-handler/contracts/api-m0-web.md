# Contract: the web subset of M0

These symbols are the first part of 021; their behaviour is the standard's and 021 adds the rest of each class.

### `Request.prototype.method`

```ts
readonly method: string;
```

The request method in upper case.

### `Request.prototype.url`

```ts
readonly url: string;
```

The absolute URL built from the `Host` header and the request target.

### `Request.prototype.headers`

```ts
readonly headers: Headers;
```

The request headers.

### `Request.prototype.text`

```ts
text(): Promise<string>;
```

Reads the body as UTF-8.

### `Request.prototype.json`

```ts
json(): Promise<unknown>;
```

Reads the body and parses it as JSON (019 FR on `JSON.parse`).

### `Response`

```ts
constructor(body?: string | null, init?: { status?: i32; statusText?: string; headers?: HeadersInit });
```

Creates a response.

### `Response.json`

```ts
static json<T>(value: T, init?: ResponseInit): Response;
```

A JSON response with a serializer generated for `T`.

### `Response.prototype.status`

```ts
readonly status: i32;
```

The status code.

### `Headers.prototype.get`

```ts
get(name: string): string | null;
```

Case-insensitive lookup; combined values joined by `", "`.

### `Headers.prototype.set`

```ts
set(name: string, value: string): void;
```

Replaces a header.

### `Headers.prototype.has`

```ts
has(name: string): boolean;
```

True when the header exists.

### `URL.prototype.pathname`

```ts
readonly pathname: string;
```

The path of the URL.

### `URL.prototype.search`

```ts
readonly search: string;
```

The query with its `?`, or the empty string.

### `URLSearchParams.prototype.get`

```ts
get(name: string): string | null;
```

The first value of a query parameter.
