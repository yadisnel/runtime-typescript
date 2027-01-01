# Contract: encodings, compressed streams and forms

The entry points of `rt-abi` for `std/web/`, under the rules of `api-rt-abi.md`.
Those that take a string read a lone surrogate as U+FFFD.

### `rt_encoding_number`

```rust
extern "C" fn rt_encoding_number(label: *mut u8) -> i64;
```

The number of the encoding that `label` names, in the order of the table of the Encoding Standard, or -1.

### `rt_encoding_name`

```rust
extern "C-unwind" fn rt_encoding_name(encoding: i64, region: u8) -> *mut u8;
```

The name of an encoding, in lower case.

### `rt_encoding_size`

```rust
extern "C" fn rt_encoding_size(s: *mut u8) -> i64;
```

How many bytes `s` has in UTF-8.

### `rt_encoding_units`

```rust
extern "C" fn rt_encoding_units(s: *mut u8, size: i64) -> i64;
```

How many UTF-16 units the first `size` bytes of `s` are, which end with a character.

### `rt_encoding_put`

```rust
extern "C" fn rt_encoding_put(to: *mut u8, start: i64, end: i64, s: *mut u8) -> i64;
```

Writes `s` in UTF-8 in the array of bytes `to`, from its byte `start` to its byte `end`: the characters that fit whole.
Gives how many bytes it wrote.

### `rt_encoding_decode`

```rust
extern "C-unwind" fn rt_encoding_decode(encoding: i64, state: *mut u8, input: *mut u8, start: i64, end: i64, asked: i64, region: u8) -> *mut u8;
```

The text of the bytes of `input` from `start` to `end`. `state` is an array of 8 bytes, all 0 at first, where a decoder
keeps the end of a chunk for the next one. `asked` adds up 1 to throw `TypeError` `ERR_ENCODING_INVALID_DATA` for bytes that
are not valid, 2 to keep the mark of the order of the bytes, and 4 when more bytes follow.

### `rt_base64_read`

```rust
extern "C-unwind" fn rt_base64_read(s: *mut u8, region: u8) -> *mut u8;
```

What `atob` gives for `s`, or a text with U+0100 when `s` is not base64.

### `rt_base64_write`

```rust
extern "C-unwind" fn rt_base64_write(s: *mut u8, region: u8) -> *mut u8;
```

What `btoa` gives for `s`, or a text with U+0100 when `s` has a character above U+00FF.

### `rt_form_parts`

```rust
extern "C-unwind" fn rt_form_parts(bytes: *mut u8, start: i64, end: i64, kind: *mut u8, region: u8) -> *mut u8;
```

The parts of the `multipart/form-data` of type `kind` in the bytes from `start` to `end`, in an array with six strings for
each: its name, a text that is empty when it is no file, the name of the file, its type, and the two ends of its value in
the array. A malformed body gives an array with one empty string.

### `rt_url_pattern`

```rust
extern "C-unwind" fn rt_url_pattern(list: *mut u8, region: u8) -> *mut u8;
```

The pattern of a URL whose parts `list` has, each after its name. The names are those of the parts, `text` for the text of
a whole URL and `base` for the base URL. The array that it gives has four strings for each part of a URL: its pattern, its
regular expression, the names of its groups with spaces between them, and a text that is empty when it has no regular
expression of its own. When it is no pattern, the array has only the reason.

### `rt_url_pattern_input`

```rust
extern "C-unwind" fn rt_url_pattern_input(list: *mut u8, region: u8) -> *mut u8;
```

The text of each part of the URL that `list` gives in the same way, or an empty array when it is no URL.

### `rt_compression_open`

```rust
extern "C" fn rt_compression_open(format: i64, decodes: u8) -> i64;
```

The number of a new stream of the core, which decompresses when `decodes` is not 0. The formats are `brotli`, `deflate`,
`deflate-raw` and `gzip`, from 0 on. No number is used twice on a core, and the four that follow do nothing and give 0 for
a stream that is closed.

### `rt_compression_feed`

```rust
extern "C" fn rt_compression_feed(id: i64, input: *mut u8, start: i64, end: i64) -> i64;
```

Gives the stream `id` the bytes of `input` from `start` to `end`. Gives how many bytes `rt_compression_take` has then, or
that number negated less 1 when the input is malformed. A stream that decompresses stops when it has 1 MiB, with less than
another one after it: a call that gave that much is followed by one with no bytes, which goes on with the input that is
left.

### `rt_compression_finish`

```rust
extern "C" fn rt_compression_finish(id: i64) -> i64;
```

Ends the input of the stream `id`, and gives the same as `rt_compression_feed`.

### `rt_compression_take`

```rust
extern "C" fn rt_compression_take(id: i64, to: *mut u8);
```

Copies the bytes that the last call left in the stream `id` to the array of bytes `to`, which has their size.

### `rt_compression_close`

```rust
extern "C" fn rt_compression_close(id: i64);
```

Leaves the stream `id`.
