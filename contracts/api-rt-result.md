# Contract: `rt:result`

Exports of `rt:result`.

### `Result`

```ts
type Result<T, E = Error> = Ok<T> | Err<E>;
```

A discriminated union (`ok: true | false`). A result that the caller of a function only reads is in the frame of the
caller, with no allocation (009 FR-021). One that is kept in a field or in a list is an object.

### `ok`

```ts
function ok(): Result<void, never>;
function ok<T>(value: T): Result<T, never>;
```

`ok()` is the result of a function that gives no value.

### `err`

```ts
function err<E>(error: E): Result<never, E>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Result.prototype.isOk`

```ts
isOk(): this is Ok<T>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Result.prototype.isErr`

```ts
isErr(): this is Err<E>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Result.prototype.map`

```ts
map<U>(f: (v: T) => U): Result<U, E>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Result.prototype.mapErr`

```ts
mapErr<F>(f: (e: E) => F): Result<T, F>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Result.prototype.andThen`

```ts
andThen<U, F>(f: (v: T) => Result<U, F>): Result<U, E | F>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Result.prototype.orElse`

```ts
orElse<U, F>(f: (e: E) => Result<U, F>): Result<T | U, F>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Result.prototype.unwrap`

```ts
unwrap(): T;
```

Throws the error when it is an `Error`. Any other error gives a `TypeError` `ERR_UNWRAP`, whose `cause` is an `Error` with
the text of that value, since the `cause` of an error of rt is another error.

### `Result.prototype.unwrapOr`

```ts
unwrapOr(fallback: T): T;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Result.prototype.unwrapOrElse`

```ts
unwrapOrElse(f: (e: E) => T): T;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Result.prototype.expect`

```ts
expect(message: string): T;
```

Throws a `TypeError` `ERR_UNWRAP` with `message`. Its `cause` is the error, or an `Error` with its text when it is not one.

### `Result.prototype.match`

```ts
match<U>(arms: { ok: (v: T) => U; err: (e: E) => U }): U;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Result.prototype.toOption`

```ts
toOption(): Option<T>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Result.try`

```ts
function tryCatch<T>(f: () => T): Result<T, Error>;
```

Exported as `Result.try`; catches exceptions.

### `Result.fromPromise`

```ts
function fromPromise<T>(p: Promise<T>): Promise<Result<T, Error>>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Result.all`

```ts
function all<T extends readonly Result<unknown, unknown>[]>(rs: T): Result<OkTypes<T>, ErrTypes<T>>;
```

First error wins. `OkTypes<T>` has the type of the value of each result, a tuple when `T` is one, and `ErrTypes<T>` is the
type of any of their errors.

### `Option`

```ts
type Option<T> = Some<T> | None;
```

`Option<undefined>`, written or as the result of a call, is the error `type::option-undefined` (007). `T` may be a union
with `undefined`, and `void`: `isSome()` tells such a value from `none`, and `toNullable()` does not.

### `some`

```ts
function some<T>(v: T): Option<T>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `none`

```ts
const none: None;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Option.prototype.isSome`

```ts
isSome(): this is Some<T>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Option.prototype.isNone`

```ts
isNone(): this is None;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Option.prototype.map`

```ts
map<U>(f: (v: T) => U): Option<U>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Option.prototype.andThen`

```ts
andThen<U>(f: (v: T) => Option<U>): Option<U>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Option.prototype.filter`

```ts
filter(pred: (v: T) => boolean): Option<T>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Option.prototype.unwrap`

```ts
unwrap(): T;
```

`TypeError` `ERR_UNWRAP` on `none`.

### `Option.prototype.unwrapOr`

```ts
unwrapOr(fallback: T): T;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Option.prototype.okOr`

```ts
okOr<E>(e: E): Result<T, E>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Option.prototype.toNullable`

```ts
toNullable(): T | undefined;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Option.from`

```ts
function from<T>(v: T | null | undefined): Option<T>;
```

Behaviour as described; errors carry the stable codes of this specification.
