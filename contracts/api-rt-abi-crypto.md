# Contract: runtime functions of `rt:crypto`

The entry points that the native half of `rt:crypto` (046) calls. The conventions, the `region` parameter and the errors of
memory are those of [the other runtime functions](api-rt-abi.md).

An answer goes to `out`, an array of `u8`: a byte with the number of the error and then the bytes of the result, or the
text of the error. The number is 0 without an error, 1 for `ERR_CRYPTO_AUTH`, 2 for `ERR_CRYPTO_KEY`, 3 for
`ERR_CRYPTO_INPUT` and 4 for `ERR_CRYPTO_RANDOM`.

### `rt_crypto_run`

```rust
extern "C-unwind" fn rt_crypto_run(operation: i32, arrays: *mut u8, places: *mut u8, out: *mut u8);
```

Runs the operation with the number `operation` of `crates/rt-std-crypto/src/call.rs`. `arrays` is an array of arrays of
`u8`, none of them `out`. `places` is an array of `i64`: the start and the end of the data in each of the `arrays`, and then
the numbers of the operation. The array of the key, and `out` when the answer has one, are marked as secrets (011 FR-018).

### `rt_crypto_start`

```rust
extern "C" fn rt_crypto_start(promise: *mut u8, operation: i32, arrays: *mut u8, places: *mut u8, out: *mut u8);
```

The same on the blocking pool (002 FR-017), with a copy of the data. When it ends, `out` gets the answer and `promise`, a
pending promise of the heap without a value, is fulfilled. It is rejected with `ERR_BLOCKING` when the pool does not run it.
`out` is in the heap.

### `rt_crypto_hasher_new`

```rust
extern "C-unwind" fn rt_crypto_hasher_new(algorithm: i32) -> *mut u8;
```

A hash in progress without data, an object of the heap: SHA-256 when `algorithm` is 0, SHA-384 when it is 1, SHA-512 when
it is 2 and BLAKE3 when it is 3. Its state is freed when the object is dead.

### `rt_crypto_hasher_update`

```rust
extern "C" fn rt_crypto_hasher_update(hasher: *mut u8, bytes: *mut u8, start: i64, end: i64);
```

Adds the bytes from `start` to `end` of the array `bytes`.

### `rt_crypto_hasher_digest`

```rust
extern "C-unwind" fn rt_crypto_hasher_digest(hasher: *mut u8, out: *mut u8);
```

Puts in `out` the hash of the data so far, as an answer. More data can come after it.
