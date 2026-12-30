# Contract: strings of the C ABI of `rt-abi`

The entry points of `rt-abi` for the members of `String` and for what makes a string by pieces, under the rules of
`api-rt-abi.md`.

### `rt_string_from_utf8`

```rust
extern "C-unwind" fn rt_string_from_utf8(ptr: *const u8, len: usize, region: u8) -> *mut u8;
```

Creates a string from bytes. Bytes that are not UTF-8 throw `TypeError` `ERR_ENCODING_INVALID_DATA`.

### `rt_string_concat`

```rust
extern "C-unwind" fn rt_string_concat(a: *mut u8, b: *mut u8, region: u8) -> *mut u8;
```

Concatenates two strings; past the longest string it throws `RangeError` `ERR_STRING_TOO_LONG`. With an empty operand it
gives the other one when that one lives long enough for `region`.

### `rt_string_compare`

```rust
extern "C" fn rt_string_compare(a: *mut u8, b: *mut u8) -> i32;
```

UTF-16 code-unit order (004): −1, 0 or 1.

### `rt_string_utf16_index`

```rust
extern "C" fn rt_string_utf16_index(s: *mut u8, index: i64) -> i64;
```

Byte offset of the code point that holds the UTF-16 unit at `index`, the byte length for the end of the string, and −1
outside it. It may build the string's index, in the heap.

### `rt_string_length`

```rust
extern "C" fn rt_string_length(s: *mut u8) -> i64;
```

`s.length`: the UTF-16 units.

### `rt_string_equals`

```rust
extern "C" fn rt_string_equals(a: *mut u8, b: *mut u8) -> u8;
```

`a === b`: 1 when the bytes are equal, else 0.

### `rt_string_next`

```rust
extern "C" fn rt_string_next(s: *mut u8, offset: i64) -> i64;
```

The byte offset of the code point after the one at the byte `offset`, or −1 when `offset` is the end of the string. An
iteration by code points starts at 0 and ends at −1; `rt_string_symbol` gives the string of each step.

### `rt_string_symbol`

```rust
extern "C-unwind" fn rt_string_symbol(s: *mut u8, offset: i64, region: u8) -> *mut u8;
```

The string with the code point at the byte `offset`, which starts one. An ASCII character is a string of read-only
memory, here and in the other functions that give one character.

### `rt_string_char_at`

```rust
extern "C-unwind" fn rt_string_char_at(s: *mut u8, index: i64, region: u8) -> *mut u8;
```

`s.charAt(index)`: the string with the unit at `index`, or `""` outside the string. `s[index]` and `s.at(index)` compare
`index` with the length first, because they give `undefined` there.

### `rt_string_char_code_at`

```rust
extern "C" fn rt_string_char_code_at(s: *mut u8, index: i64) -> f64;
```

`s.charCodeAt(index)`: `NaN` outside the string.

### `rt_string_code_point_at`

```rust
extern "C" fn rt_string_code_point_at(s: *mut u8, index: i64) -> i32;
```

`s.codePointAt(index)`: −1 outside the string, where the method gives `undefined`.

### `rt_string_from_code_point`

```rust
extern "C-unwind" fn rt_string_from_code_point(point: i32, region: u8) -> *mut u8;
```

`String.fromCodePoint(point)`. A value that is no code point throws `RangeError` `ERR_CODE_POINT`.
`String.fromCharCode(code)` is the same function with `code & 0xFFFF`.

### `rt_string_slice`

```rust
extern "C-unwind" fn rt_string_slice(s: *mut u8, start: i64, end: i64, region: u8) -> *mut u8;
```

`s.slice(start, end)`: a negative index counts from the end.

### `rt_string_substring`

```rust
extern "C-unwind" fn rt_string_substring(s: *mut u8, start: i64, end: i64, region: u8) -> *mut u8;
```

`s.substring(start, end)`: a negative index is 0, and the smaller one is the start.

### `rt_string_index_of`

```rust
extern "C" fn rt_string_index_of(s: *mut u8, search: *mut u8, from: i64) -> i64;
```

`s.indexOf(search, from)`: −1 when there is none. `s.includes(search, from)` compares the result with −1.

### `rt_string_last_index_of`

```rust
extern "C" fn rt_string_last_index_of(s: *mut u8, search: *mut u8, from: i64) -> i64;
```

`s.lastIndexOf(search, from)`: −1 when there is none.

### `rt_string_starts_with`

```rust
extern "C" fn rt_string_starts_with(s: *mut u8, search: *mut u8, position: i64) -> u8;
```

`s.startsWith(search, position)`: 1 or 0.

### `rt_string_ends_with`

```rust
extern "C" fn rt_string_ends_with(s: *mut u8, search: *mut u8, end: i64) -> u8;
```

`s.endsWith(search, end)`: 1 or 0.

### `rt_string_repeat`

```rust
extern "C-unwind" fn rt_string_repeat(s: *mut u8, count: i64, region: u8) -> *mut u8;
```

`s.repeat(count)`. A negative count, or the greatest `i64`, which stands for `Infinity`, throws `RangeError`
`ERR_REPEAT_COUNT`.

### `rt_string_pad`

```rust
extern "C-unwind" fn rt_string_pad(s: *mut u8, length: i64, fill: *mut u8, at_end: u8, region: u8) -> *mut u8;
```

`s.padStart(length, fill)` with `at_end` 0 and `s.padEnd(length, fill)` with 1.

### `rt_string_trim`

```rust
extern "C-unwind" fn rt_string_trim(s: *mut u8, sides: u32, region: u8) -> *mut u8;
```

`s.trimStart()` with `sides` 1, `s.trimEnd()` with 2 and `s.trim()` with 3.

### `rt_string_replace`

```rust
extern "C-unwind" fn rt_string_replace(
    s: *mut u8,
    search: *mut u8,
    replacement: *mut u8,
    all: u8,
    region: u8,
) -> *mut u8;
```

`s.replace(search, replacement)` with `all` 0 and `s.replaceAll(search, replacement)` with 1, where both are strings; `$$`,
`$&`, `` $` `` and `$'` in the replacement mean what ECMAScript says. With a function as the replacement, the lowering loops
over `rt_string_index_of`.

### `rt_string_split`

```rust
extern "C-unwind" fn rt_string_split(s: *mut u8, separator: *mut u8, limit: i64, region: u8) -> *mut u8;
```

`s.split(separator, limit)`: an array of strings. A negative limit is none.

### `rt_string_join`

```rust
extern "C-unwind" fn rt_string_join(array: *mut u8, separator: *mut u8, region: u8) -> *mut u8;
```

`array.join(separator)` of an array of strings, in one allocation. A template literal with many parts is the join of its
parts with `""`.

### `rt_string_to_lower_case`

```rust
extern "C-unwind" fn rt_string_to_lower_case(s: *mut u8, region: u8) -> *mut u8;
```

`s.toLowerCase()`, with the full mappings of Unicode.

### `rt_string_to_upper_case`

```rust
extern "C-unwind" fn rt_string_to_upper_case(s: *mut u8, region: u8) -> *mut u8;
```

`s.toUpperCase()`, with the full mappings of Unicode.

### `rt_string_is_well_formed`

```rust
extern "C" fn rt_string_is_well_formed(s: *mut u8) -> u8;
```

`s.isWellFormed()`: 0 when the string has a lone surrogate, else 1.

### `rt_string_uri_encode`

```rust
extern "C-unwind" fn rt_string_uri_encode(s: *mut u8, component: u8, region: u8) -> *mut u8;
```

`encodeURIComponent(s)`, or `encodeURI(s)` when `component` is 0. A lone surrogate throws `URIError` `ERR_URI`.

### `rt_string_uri_decode`

```rust
extern "C-unwind" fn rt_string_uri_decode(s: *mut u8, component: u8, region: u8) -> *mut u8;
```

`decodeURIComponent(s)`, or `decodeURI(s)` when `component` is 0. An escape that is not of UTF-8 throws `URIError`
`ERR_URI`.

### `rt_string_to_well_formed`

```rust
extern "C-unwind" fn rt_string_to_well_formed(s: *mut u8, region: u8) -> *mut u8;
```

`s.toWellFormed()`.

### `rt_string_normalize`

```rust
extern "C-unwind" fn rt_string_normalize(s: *mut u8, form: *mut u8, region: u8) -> *mut u8;
```

`s.normalize(form)`. A form that is not `NFC`, `NFD`, `NFKC` or `NFKD` throws `RangeError` `ERR_NORMAL_FORM`.

### `rt_string_to_locale_case`

```rust
extern "C-unwind" fn rt_string_to_locale_case(s: *mut u8, tag: *mut u8, upper: u8, region: u8) -> *mut u8;
```

`s.toLocaleUpperCase(tag)`, or `s.toLocaleLowerCase(tag)` when `upper` is 0. `tag` passed `rt_locale_checked`, or is empty
for the rules of no language.

### `rt_locale_checked`

```rust
extern "C-unwind" fn rt_locale_checked(tag: *mut u8) -> *mut u8;
```

`tag` itself. One that the grammar of ECMA-402 does not have throws `RangeError` `ERR_LOCALE`.

### `rt_string_buffer_new`

```rust
extern "C-unwind" fn rt_string_buffer_new(region: u8) -> *mut u8;
```

An empty append buffer, for the concatenations of a loop (004 FR-016): an array of bytes, which only the two functions
below read and write.

### `rt_string_buffer_append`

```rust
extern "C-unwind" fn rt_string_buffer_append(buffer: *mut u8, s: *mut u8);
```

Adds `s` at the end of the buffer. Past the longest string it throws `RangeError` `ERR_STRING_TOO_LONG`.

### `rt_string_buffer_finish`

```rust
extern "C-unwind" fn rt_string_buffer_finish(buffer: *mut u8, region: u8) -> *mut u8;
```

The string with what the buffer holds. The buffer stays as it is.

### `rt_string_build`

```rust
extern "C-unwind" fn rt_string_build(held: *mut u8, s: *mut u8, region: u8) -> *mut u8;
```

Adds `s` to `held`, what a loop has built (004 FR-016), and gives what holds both: a new string while it has less than
128 bytes, and from there on an append buffer, which later calls write and give back. Only this function and
`rt_string_built` read the result. Past the longest string it throws `RangeError` `ERR_STRING_TOO_LONG`.

### `rt_string_built`

```rust
extern "C-unwind" fn rt_string_built(held: *mut u8, region: u8) -> *mut u8;
```

The string of what a loop has built.
