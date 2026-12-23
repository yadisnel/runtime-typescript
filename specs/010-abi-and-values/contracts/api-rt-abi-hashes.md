# Contract: hashes of keys of the C ABI of `rt-abi`

The entry points of [`rt-abi`](api-rt-abi.md) for the keys of `Map`, `Set` (019) and `HashMap` (023).

### `rt_hash_secret`

```rust
extern "C" fn rt_hash_secret() -> i32;
```

The secret that a new table makes its hashes with: 0, the one that each process picks. In a program that a build runs
(015) it is 1, a secret that every process knows, because the tables it makes go into the executable. A table of a build
that gets a key later makes its hashes again with 0.

### `rt_string_hash`

```rust
extern "C" fn rt_string_hash(s: *mut u8, secret: i32) -> i32;
```

The hash of `s` as the key of a `Map` or a `Set`, from 0 to 2^31 - 1. It is of its text, with `secret`.
Nobody outside can prepare many keys with the same hash under the secret of a process.

### `rt_number_hash`

```rust
extern "C" fn rt_number_hash(number: f64, secret: i32) -> i32;
```

The same for a number: 0 and -0 have one hash, and so does every `NaN`.

### `rt_integer_hash`

```rust
extern "C" fn rt_integer_hash(number: i64, secret: i32) -> i32;
```

The hash of a whole number of 64 bits. `HashMap` calls it and `rt_hash_join` (023).

### `rt_hash_join`

```rust
extern "C" fn rt_hash_join(before: i32, part: i32, secret: i32) -> i32;
```

The hash of a key of several parts: `before` is that of the ones already read and `part` that of the next one.

### `rt_bigint_hash`

```rust
extern "C" fn rt_bigint_hash(value: u64, secret: i32) -> i32;
```

The same for a `bigint`, by its value.

### `rt_object_hash`

```rust
extern "C" fn rt_object_hash(object: *mut u8) -> i32;
```

The same for an object, by its address, which the collector does not change. It is always of the secret of the process:
another process has the object at another address.
