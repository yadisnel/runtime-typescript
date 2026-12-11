# Contract: `URL`, `URLSearchParams` and `URLPattern`

WHATWG URL and URL Pattern.

### `URL`

```ts
constructor(url: string | URL, base?: string | URL);
```

WHATWG URL parser, own implementation in Rust with the WPT URL tests.

### `URL.canParse`

```ts
static canParse(url: string | URL, base?: string | URL): boolean;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `URL.parse`

```ts
static parse(url: string | URL, base?: string | URL): URL | null;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `URL.prototype.href`

```ts
href: string;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `URL.prototype.protocol`

```ts
protocol: string;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `URL.prototype.username`

```ts
username: string;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `URL.prototype.password`

```ts
password: string;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `URL.prototype.host`

```ts
host: string;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `URL.prototype.hostname`

```ts
hostname: string;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `URL.prototype.port`

```ts
port: string;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `URL.prototype.pathname`

```ts
pathname: string;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `URL.prototype.search`

```ts
search: string;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `URL.prototype.hash`

```ts
hash: string;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `URL.prototype.origin`

```ts
readonly origin: string;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `URL.prototype.searchParams`

```ts
readonly searchParams: URLSearchParams;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `URL.prototype.toString`

```ts
toString(): string;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `URL.prototype.toJSON`

```ts
toJSON(): string;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `URLSearchParams`

```ts
constructor(init?: string | [string, string][] | HashMapLike<string, string>);
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `URLSearchParams.prototype.append`

```ts
append(name: string, value: string): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `URLSearchParams.prototype.delete`

```ts
delete(name: string, value?: string): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `URLSearchParams.prototype.get`

```ts
get(name: string): string | null;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `URLSearchParams.prototype.getAll`

```ts
getAll(name: string): string[];
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `URLSearchParams.prototype.has`

```ts
has(name: string, value?: string): boolean;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `URLSearchParams.prototype.set`

```ts
set(name: string, value: string): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `URLSearchParams.prototype.sort`

```ts
sort(): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `URLSearchParams.prototype.size`

```ts
readonly size: i64;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `URLSearchParams.prototype.toString`

```ts
toString(): string;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `URLSearchParams.prototype.forEach`

```ts
forEach(f: (value: string, name: string) => void): void;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `URLSearchParams.prototype.entries`

```ts
entries(): URLSearchParamsIterator<[string, string]>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `URLSearchParams.prototype.keys`

```ts
keys(): URLSearchParamsIterator<string>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `URLSearchParams.prototype.values`

```ts
values(): URLSearchParamsIterator<string>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `URLPattern`

```ts
constructor(input?: string | URLPatternInit, baseURL?: string);
```

The URL Pattern standard; patterns given as literals compile at build time.

### `URLPattern.prototype.test`

```ts
test(input?: string | URLPatternInit, baseURL?: string): boolean;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `URLPattern.prototype.exec`

```ts
exec(input?: string | URLPatternInit, baseURL?: string): URLPatternResult | null;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.
