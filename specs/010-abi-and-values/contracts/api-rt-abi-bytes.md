# Contract: bytes of the C ABI of `rt-abi`

The entry points of `rt-abi` for `rt:bytes` (024), under the rules of `api-rt-abi.md`. `bytes` and `other` are arrays of
`u8`, a place is in bytes and inside the length of its array, and a range goes from its first place to before its last.

### `rt_bytes_check`

```rust
extern "C-unwind" fn rt_bytes_check(bytes: *mut u8);
```

Throws `TypeError` `ERR_VIEW_MUTATED` when `rt_object_freeze` has marked the array: a `Bytes` shares it.

### `rt_bytes_compare`

```rust
extern "C" fn rt_bytes_compare(bytes: *mut u8, start: i64, end: i64, other: *mut u8, from: i64, to: i64) -> i32;
```

-1, 0 or 1 when the first range goes before the second one, is the same or goes after. A byte is a number from 0 to 255.

### `rt_bytes_index_of`

```rust
extern "C" fn rt_bytes_index_of(bytes: *mut u8, start: i64, end: i64, other: *mut u8, from: i64, to: i64) -> i64;
```

The first place of the range of `other` inside that of `bytes`, counted from the start of `bytes`, or -1. An empty range
is at `start`. The time grows with the sum of both lengths.

### `rt_bytes_index_of_byte`

```rust
extern "C" fn rt_bytes_index_of_byte(bytes: *mut u8, start: i64, end: i64, byte: u8) -> i64;
```

The same for one byte.

### `rt_bytes_same`

```rust
extern "C" fn rt_bytes_same(bytes: *mut u8, start: i64, other: *mut u8, from: i64, length: i64) -> u8;
```

1 when the `length` bytes from `start` and from `from` are the same. The time depends on `length` alone.

### `rt_bytes_to_text`

```rust
extern "C-unwind" fn rt_bytes_to_text(bytes: *mut u8, start: i64, end: i64, fatal: u8, region: u8) -> *mut u8;
```

The string of the UTF-8 of the range. Each wrong sequence is U+FFFD when `fatal` is 0, and throws `TypeError`
`ERR_ENCODING_INVALID_DATA` when it is not.

### `rt_bytes_in_text`

```rust
extern "C" fn rt_bytes_in_text(text: *mut u8) -> i64;
```

How many bytes a string has in UTF-8. A surrogate without its pair has the three of U+FFFD.

### `rt_bytes_put_text`

```rust
extern "C" fn rt_bytes_put_text(bytes: *mut u8, at: i64, text: *mut u8);
```

Writes the UTF-8 of a string from `at` on, with U+FFFD for each surrogate without its pair. There is room for it.
