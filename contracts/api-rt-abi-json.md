# Contract: the JSON reader of the runtime

The functions of `crates/rt-abi/src/json_read.rs`, which the decoders of each type and `std/json` call. They
follow the rules of `api-rt-abi.md`: a text is a string of rt, and a function that throws leaves its
exception to the caller.

`reader` is an array of `i64` that the program makes empty and `rt_json_read_open` fills. Its words are the state of the
reader (0 to 10, where word 0 is how many marks of the index are before the next token and word 1 how many arrays and
objects are open), the last value read (11), the number of marks (12) and the marks, two in each word. Every function
gets the text and the reader. One that meets what JSON does not have throws the `SyntaxError` of `rt_json_parse`, with
its line and its column.

### `rt_json_read_open`

```rust
extern "C-unwind" fn rt_json_read_open(text: *mut u8, reader: *mut u8);
```

Indexes `text` and leaves in `reader`, an empty array of `i64`, a reader at its start.

### `rt_json_read_next`

```rust
extern "C-unwind" fn rt_json_read_next(text: *mut u8, reader: *mut u8) -> i64;
```

What the next value is: 1 `null`, 2 a boolean, 3 a number, 4 a string, 5 an array and 6 an object.

### `rt_json_read_scalar`

```rust
extern "C-unwind" fn rt_json_read_scalar(text: *mut u8, reader: *mut u8) -> i64;
```

Reads `null`, a boolean or a number. It leaves 0 or 1, or the bits of the `f64`, in the word 11 of `reader`, and gives
1, or 3 for a number over the largest `f64`.

### `rt_json_read_integer`

```rust
extern "C-unwind" fn rt_json_read_integer(text: *mut u8, reader: *mut u8, bits: i32, is_unsigned: u8) -> i64;
```

Reads a number as an integer of `bits` bits and leaves it in the word 11 of `reader`. It gives 1; 2 for a number with
decimals and 3 for one that the type does not hold.

### `rt_json_read_is_decimal`

```rust
extern "C-unwind" fn rt_json_read_is_decimal(text: *mut u8, reader: *mut u8) -> i64;
```

1 when the next value, a number or a string, writes a value of `decimal`, and 3 when it does not. It stays before the
value.

### `rt_json_read_decimal`

```rust
extern "C-unwind" fn rt_json_read_decimal(text: *mut u8, reader: *mut u8) -> Words;
```

Reads the number or the string that `rt_json_read_is_decimal` accepted.

### `rt_json_read_text`

```rust
extern "C-unwind" fn rt_json_read_text(text: *mut u8, reader: *mut u8, region: u8) -> *mut u8;
```

Reads a string.

### `rt_json_read_raw`

```rust
extern "C-unwind" fn rt_json_read_raw(text: *mut u8, reader: *mut u8, region: u8) -> *mut u8;
```

Goes over a value and gives its text as it is written.

### `rt_json_read_enter`

```rust
extern "C-unwind" fn rt_json_read_enter(text: *mut u8, reader: *mut u8);
```

Enters an array or an object.

### `rt_json_read_more`

```rust
extern "C-unwind" fn rt_json_read_more(text: *mut u8, reader: *mut u8) -> i64;
```

1 when the innermost array or object has another entry, which comes next, and 2 when it ended.

### `rt_json_read_key`

```rust
extern "C-unwind" fn rt_json_read_key(text: *mut u8, reader: *mut u8, region: u8) -> *mut u8;
```

Reads the key of an entry.

### `rt_json_read_place`

```rust
extern "C-unwind" fn rt_json_read_place(text: *mut u8, reader: *mut u8, names: *mut u8) -> i64;
```

Reads the key of an entry and gives its place in `names` plus 2; 1 when it is none of them. `names` has a name in each
line, in which a line feed is `\n` and a backslash is `\\`.

### `rt_json_read_skip`

```rust
extern "C-unwind" fn rt_json_read_skip(text: *mut u8, reader: *mut u8);
```

Goes over a value.

### `rt_json_read_end`

```rust
extern "C-unwind" fn rt_json_read_end(text: *mut u8, reader: *mut u8);
```

Checks that nothing follows the value.

### `rt_json_read_back`

```rust
extern "C" fn rt_json_read_back(reader: *mut u8, mark: i64, depth: i64);
```

Takes a reader back to where it had `mark` marks before it and `depth` arrays and objects open. Once it has read again
256 times the bytes of the text, and 1 MiB at least, the next function that reads throws a `SyntaxError` with the code
`ERR_JSON_UNION`.

### `rt_json_read_unknown`

```rust
extern "C-unwind" fn rt_json_read_unknown(text: *mut u8, reader: *mut u8, made: *mut u8);
```

Reads a value of any type and adds it to `made`, an array of `unknown` of the heap, as `rt_json_parse` does.

### `rt_json_read_paths`

```rust
extern "C-unwind" fn rt_json_read_paths(text: *mut u8, reader: *mut u8, places: *mut u8, region: u8) -> *mut u8;
```

The JSON pointers (RFC 6901) of `places`, an array of strings. Each one has the digits of how many marks were before a
value, the word 0 of `reader` before it was read, and the end that goes after its pointer. The result is an array of
strings. A key or a place that would make a pointer longer than 1,024 bytes is `…` in it.

### `rt_json_read_unique`

```rust
extern "C-unwind" fn rt_json_read_unique(text: *mut u8, reader: *mut u8, region: u8) -> *mut u8;
```

The text of the same value where each object has a key once, with the last of its values; `text` itself when no key is
repeated.
