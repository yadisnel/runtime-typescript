# Contract: `rt:ffi`

What the modules that `rt check` writes in `.rt/` for the crates and the C libraries of a project import. A program has no
use for it. It also exports `Bytes`, `Reader` and `Writer` of [`rt:bytes`](api-rt-bytes.md).
The bytes that these functions write and read are those of [the values between rt and a crate](ffi-calls.md).

### `ffiGiven`

```ts
function ffiGiven(bytes: Handle): Bytes;
```

The bytes that a shim gave.

### `ffiSettled`

```ts
function ffiSettled(job: i64): Promise<Bytes>;
```

The bytes that a job on another thread leaves. The promise is rejected with the error of the function of the crate.

### `ffiPutCount`

```ts
function ffiPutCount<T>(to: Writer, values: readonly T[]): void;
```

Writes how many elements a list has. It throws a `RangeError` when there are 2^32 or more.

### `ffiCount`

```ts
function ffiCount(from: Reader): i64;
```

Reads how many parts follow.

### `ffiPutText`

```ts
function ffiPutText(to: Writer, text: string): void;
```

Writes a text in UTF-8 after its length.

### `ffiPutBytes`

```ts
function ffiPutBytes(to: Writer, bytes: Bytes | Uint8Array): void;
```

Writes some bytes after their length.

### `ffiNoVariant`

```ts
function ffiNoVariant(variant: u32): Error;
```

The error of a number that no variant of the enum has.
