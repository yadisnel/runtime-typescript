# Contract: cookies of `rt:http`

Exports of `rt:http` that read and write cookies.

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
replaced, unless only one of the two is `partitioned`. It refuses what `serializeCookie` does.

### `Cookies.prototype.delete`

```ts
delete(name: string, options?: Pick<CookieOptions, "domain" | "partitioned" | "path" | "sameSite">): void;
```

The answer tells the browser to delete the one it keeps with that path and that domain, apart from the others when it is
`partitioned`. `sameSite: "none"` is for a page inside of another site, where the browser takes no other cookie. The line
has `Secure` only for those two and for a name with a prefix: over HTTP a browser does not take a cookie with that word.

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
