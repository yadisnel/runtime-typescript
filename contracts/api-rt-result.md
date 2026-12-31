# Contract: `rt:result`

Exports of `rt:result`.

### `Result`

```ts
type Result<T, E = Error> = Ok<T> | Err<E>;
```

A discriminated union (`ok: true | false`). A result that the caller of a function only reads is in the frame of the
caller, with no allocation. One that is kept in a field or in a list is an object.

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

A `Result` of something that failed, with its error.

### `Result.prototype.isOk`

```ts
isOk(): this is Ok<T>;
```

Whether it is an `Ok`; it narrows the type.

### `Result.prototype.isErr`

```ts
isErr(): this is Err<E>;
```

Whether it is an `Err`; it narrows the type.

### `Result.prototype.map`

```ts
map<U>(f: (v: T) => U): Result<U, E>;
```

An `Ok` with what `f` gives for the value; an `Err` stays as it is.

### `Result.prototype.mapErr`

```ts
mapErr<F>(f: (e: E) => F): Result<T, F>;
```

An `Err` with what `f` gives for the error; an `Ok` stays as it is.

### `Result.prototype.andThen`

```ts
andThen<U, F>(f: (v: T) => Result<U, F>): Result<U, E | F>;
```

What `f` gives for the value of an `Ok`; an `Err` stays as it is.

### `Result.prototype.orElse`

```ts
orElse<U, F>(f: (e: E) => Result<U, F>): Result<T | U, F>;
```

What `f` gives for the error of an `Err`; an `Ok` stays as it is.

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

The value of an `Ok`, or `fallback`.

### `Result.prototype.unwrapOrElse`

```ts
unwrapOrElse(f: (e: E) => T): T;
```

The value of an `Ok`, or what `f` gives for the error.

### `Result.prototype.expect`

```ts
expect(message: string): T;
```

Throws a `TypeError` `ERR_UNWRAP` with `message`. Its `cause` is the error, or an `Error` with its text when it is not one.

### `Result.prototype.match`

```ts
match<U>(arms: { ok: (v: T) => U; err: (e: E) => U }): U;
```

What `arms.ok` gives for the value, or what `arms.err` gives for the error.

### `Result.prototype.toOption`

```ts
toOption(): Option<T>;
```

A `Some` with the value of an `Ok`; `none` for an `Err`, whose error is lost.

### `Result.try`

```ts
function tryCatch<T>(f: () => T): Result<T, Error>;
```

Exported as `Result.try`; catches exceptions.

### `Result.fromPromise`

```ts
function fromPromise<T>(p: Promise<T>): Promise<Result<T, Error>>;
```

An `Ok` with the value of the promise, or an `Err` with the reason of its rejection. The error of a promise
rejected with a value that is no `Error` is the `TypeError` `ERR_BAD_CAST` of JD-004. The promise that it gives does not reject.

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

`Option<undefined>`, written or as the result of a call, is the error `type::option-undefined`. `T` may be a union
with `undefined`, and `void`: `isSome()` tells such a value from `none`, and `toNullable()` does not.

### `some`

```ts
function some<T>(v: T): Option<T>;
```

An `Option` with the value `v`.

### `none`

```ts
const none: None;
```

The `Option` without a value.

### `Option.prototype.isSome`

```ts
isSome(): this is Some<T>;
```

Whether it has a value; it narrows the type.

### `Option.prototype.isNone`

```ts
isNone(): this is None;
```

Whether it has no value; it narrows the type.

### `Option.prototype.map`

```ts
map<U>(f: (v: T) => U): Option<U>;
```

An `Option` with what `f` gives for the value; `none` stays as it is.

### `Option.prototype.andThen`

```ts
andThen<U>(f: (v: T) => Option<U>): Option<U>;
```

What `f` gives for the value; `none` stays as it is.

### `Option.prototype.filter`

```ts
filter(pred: (v: T) => boolean): Option<T>;
```

The same option when it has a value and `pred` gives `true` for it, or `none`.

### `Option.prototype.unwrap`

```ts
unwrap(): T;
```

`TypeError` `ERR_UNWRAP` on `none`.

### `Option.prototype.unwrapOr`

```ts
unwrapOr(fallback: T): T;
```

The value, or `fallback`.

### `Option.prototype.okOr`

```ts
okOr<E>(e: E): Result<T, E>;
```

An `Ok` with the value, or an `Err` with `e`.

### `Option.prototype.toNullable`

```ts
toNullable(): T | undefined;
```

The value, or `undefined`.

### `Option.from`

```ts
function from<T>(v: T | null | undefined): Option<T>;
```

`none` for `null` and `undefined`, and a `Some` with any other value.
