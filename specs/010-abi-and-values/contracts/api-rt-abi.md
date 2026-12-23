# Contract: runtime functions called by generated code

All are C symbols of `crates/rt-abi`, called with the C convention of the platform. The ones declared
`extern "C-unwind"` can throw: an exception leaves them as it leaves a compiled function (005). The others never do.

A `region` is 0 for the heap and 1 for the current arena; without an arena, 1 is the heap too. A pointer parameter is a
live object of the kind the text names. When a function that allocates finds no memory after a full collection, it throws
`RangeError` `ERR_OUT_OF_MEMORY` in a request and ends the process with code 137 outside one (011 FR-012).

An index or a count is a number turned into an integer as ECMAScript does (`ToIntegerOrInfinity`) and held in an `i64`: an
infinity is the greatest or the least `i64`, and so is the end of a call that gives none. The functions that make a string
from one string give that same string when it is the result and lives long enough for `region`. A function that reads an
index may build the index of the string in the heap, which can run a collection.

Before the first call on a core the runtime makes its heap (`Heap::init_core`) and calls `rt_abi::start_core`.

### `rt_alloc_heap`

```rust
extern "C-unwind" fn rt_alloc_heap(type_id: u32, size: u32) -> *mut u8;
```

Allocates in the core's heap; may run a collection (safepoint).

### `rt_alloc_arena`

```rust
extern "C-unwind" fn rt_alloc_arena(type_id: u32, size: u32) -> *mut u8;
```

Allocates in the current request arena, or in the heap when no arena is active.

### `rt_alloc_beside`

```rust
extern "C-unwind" fn rt_alloc_beside(type_id: u32, size: u32, held: *mut u8) -> *mut u8;
```

Allocates an object that will hold `held`: in the current arena when `held` is in an arena, and else in the heap. `held`
can be any word: `null`, `undefined` and a small `bigint` are in no arena.

### `rt_alloc_array`

```rust
extern "C-unwind" fn rt_alloc_array(type_id: u32, elem_type: u32, elem_size: u32, capacity: i64, region: u8) -> *mut u8;
```

Allocates an empty array of the type `type_id` with room for `capacity` elements: 3 for the arrays of strings, and the id
of the program for the others (012 `contracts/program-object.md`). `elem_type` is the type id whose pointer map describes one
element (`contracts/layouts.md`). With a capacity of 0 there is no buffer.

### `rt_array_grow`

```rust
extern "C-unwind" fn rt_array_grow(array: *mut u8, elem_type: u32, elem_size: u32, min_capacity: i64);
```

Gives an array a buffer for `min_capacity` elements or more, at least double the one it has, and copies the elements in
use. An array that has the room stays as it is.

### `rt_write_barrier`

```rust
extern "C" fn rt_write_barrier(object: *mut u8, field: *mut *mut u8, value: *mut u8);
```

Runs before `value` is stored at `field` of `object`, in every build; it does not store it. For an element, `object` is the
array and `field` the slot in its buffer. It marks the card of an old object that gets a young one, tells an incremental
mark what was stored, and ends the process when an arena pointer would enter the heap (011 FR-016). The stores that fill a
new object need no barrier until the next call of this contract that can allocate.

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

### `rt_string_hash`

```rust
extern "C" fn rt_string_hash(s: *mut u8) -> i32;
```

The hash of `s` as the key of a `Map` or a `Set`, from 0 to 2^31 - 1. It is of its text, with a secret that each process
picks, so nobody outside can prepare many keys with the same hash. The three functions below use that secret too.

### `rt_number_hash`

```rust
extern "C" fn rt_number_hash(number: f64) -> i32;
```

The same for a number: 0 and -0 have one hash, and so does every `NaN`.

### `rt_bigint_hash`

```rust
extern "C" fn rt_bigint_hash(value: u64) -> i32;
```

The same for a `bigint`, by its value.

### `rt_object_hash`

```rust
extern "C" fn rt_object_hash(object: *mut u8) -> i32;
```

The same for an object, by its address, which the collector does not change.

### `rt_text_segments`

```rust
extern "C-unwind" fn rt_text_segments(s: *mut u8, words: u8, region: u8) -> *mut u8;
```

The extended grapheme clusters of `s` (UAX #29) in an array of strings, or its words and what is between them when
`words` is not 0. `rt:text` calls it and the five that follow (025).

### `rt_text_fold`

```rust
extern "C-unwind" fn rt_text_fold(s: *mut u8, region: u8) -> *mut u8;
```

The full case folding of `s`.

### `rt_text_title`

```rust
extern "C-unwind" fn rt_text_title(word: *mut u8, tag: *mut u8, region: u8) -> *mut u8;
```

`word` in title case. `tag` passed `rt_locale_checked`, or is empty for the rules of no language.

### `rt_text_unescape`

```rust
extern "C-unwind" fn rt_text_unescape(s: *mut u8, region: u8) -> *mut u8;
```

`s` with the characters of each reference of HTML in its place: the names of the HTML standard and the numbers. What is
not a reference stays as it is.

### `rt_text_width`

```rust
extern "C" fn rt_text_width(s: *mut u8) -> i64;
```

The cells of a terminal that `s` takes (UAX #11).

### `rt_text_class`

```rust
extern "C" fn rt_text_class(point: i64) -> i64;
```

What the code point `point` is in a word: 0 nothing, 1 a letter, 2 a capital, 3 a number and 4 a mark.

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

### `rt_number_to_string`

```rust
extern "C-unwind" fn rt_number_to_string(value: f64, radix: u32, region: u8) -> *mut u8;
```

ECMAScript number formatting. A radix outside 2 to 36 throws `RangeError` `ERR_RADIX`.

### `rt_integer_to_string`

```rust
extern "C-unwind" fn rt_integer_to_string(value: i64, region: u8) -> *mut u8;
```

The decimal digits of an integer of a signed type or of up to 32 bits.

### `rt_unsigned_to_string`

```rust
extern "C-unwind" fn rt_unsigned_to_string(value: u64, region: u8) -> *mut u8;
```

The decimal digits of a `u64`.

### `rt_string_to_number`

```rust
extern "C" fn rt_string_to_number(s: *mut u8) -> f64;
```

ECMAScript number parsing.

### `rt_number_remainder`

```rust
extern "C" fn rt_number_remainder(a: f64, b: f64) -> f64;
```

`a % b`, with the sign of `a`.

### `rt_number_power`

```rust
extern "C" fn rt_number_power(a: f64, b: f64) -> f64;
```

`a ** b`. A base of 1 or −1 with an exponent that is an infinity, and any base with a NaN, give `NaN`.

### `rt_number_to_int32`

```rust
extern "C" fn rt_number_to_int32(value: f64) -> i32;
```

`value | 0`. Compiled code converts by itself the values an `i64` holds and calls this function for the rest.

### `rt_number_parse_float`

```rust
extern "C" fn rt_number_parse_float(s: *mut u8) -> f64;
```

`parseFloat(s)`.

### `rt_number_parse_int`

```rust
extern "C" fn rt_number_parse_int(s: *mut u8, radix: i32) -> f64;
```

`parseInt(s, radix)`. A radix of 0 is the one the text says.

### `rt_number_to_exponential`

```rust
extern "C-unwind" fn rt_number_to_exponential(value: f64, digits: i32, region: u8) -> *mut u8;
```

`value.toExponential(digits)`, with as few digits as tell the number apart for -1. More than 100 throw `RangeError`
`ERR_DIGITS`.

### `rt_number_to_fixed`

```rust
extern "C-unwind" fn rt_number_to_fixed(value: f64, digits: i32, region: u8) -> *mut u8;
```

`value.toFixed(digits)`. A count outside 0 to 100 throws `RangeError` `ERR_DIGITS`.

### `rt_number_to_precision`

```rust
extern "C-unwind" fn rt_number_to_precision(value: f64, precision: i32, region: u8) -> *mut u8;
```

`value.toPrecision(precision)`. A precision outside 1 to 100 throws `RangeError` `ERR_DIGITS`.

### `rt_date_now`

```rust
extern "C" fn rt_date_now() -> i64;
```

`Date.now()`: the milliseconds since the epoch that the clock of the core had in this turn of the reactor.

### `rt_date_offset`

```rust
extern "C" fn rt_date_offset(time: i64, local: u8) -> i64;
```

The milliseconds that the clocks of the zone of the process add to UTC at `time`. With `local`, `time` is what the clocks
show: for a time that they jump over it is the offset before the change, and for one that they show twice that of the first.
The zone is the one that `TZ` names, read once: UTC without it and for a name that the IANA database does not have.

### `rt_date_parse`

```rust
extern "C" fn rt_date_parse(s: *mut u8) -> f64;
```

`Date.parse(s)`, with NaN for a text in another format.

### `rt_date_zone_name`

```rust
extern "C-unwind" fn rt_date_zone_name(time: i64, region: u8) -> *mut u8;
```

The English name of the time that the zone of the process has at `time`, `Central European Standard Time`, or `GMT+03:00`
for a zone without a name in CLDR.

### `rt_json_parse`

```rust
extern "C-unwind" fn rt_json_parse(text: *mut u8, made: *mut u8);
```

`JSON.parse(text)`: adds the value to `made`, an empty array of `unknown` in the heap. Its objects are dynamic objects
(`contracts/layouts.md`) and its arrays, arrays of `unknown`. A text that is not JSON throws `SyntaxError` with the line
and the column in its message, and the codes of 026: `ERR_JSON_SYNTAX`, `ERR_JSON_DEPTH`.

### `rt_json_element`

```rust
extern "C-unwind" fn rt_json_element(value: *mut u8, at: i64, made: *mut u8);
```

Adds to `made`, an array of `unknown` in the heap, the element that `value`, an array or a tuple, has at `at` when it is
called: `undefined` past its end and for any other object.

### `rt_json_object`

```rust
extern "C-unwind" fn rt_json_object(keys: *mut u8, values: *mut u8, made: *mut u8);
```

Adds to `made`, an array of `unknown` in the heap, a dynamic object with the strings of the array `keys` as its keys and
the elements of `values`, an array of `unknown`, as their values. The keys that are array indices go first, by number.

### `rt_json_string`

```rust
extern "C-unwind" fn rt_json_string(buffer: *mut u8, s: *mut u8);
```

Adds to an append buffer the JSON of a string: with its quotes, its escapes and its lone surrogates escaped.

### `rt_json_number`

```rust
extern "C-unwind" fn rt_json_number(buffer: *mut u8, value: f64);
```

Adds the JSON of a number: `null` for an infinity and a NaN.

### `rt_json_integer`

```rust
extern "C-unwind" fn rt_json_integer(buffer: *mut u8, value: i64, is_unsigned: u8);
```

Adds the digits of an integer: those of a `u64` when `is_unsigned` is not 0.

### `rt_json_key`

```rust
extern "C-unwind" fn rt_json_key(buffer: *mut u8, key: *mut u8);
```

Adds the key of the next value and its colon, after a comma unless the last thing the buffer has is the `{` of the object.

### `rt_json_enter`

```rust
extern "C-unwind" fn rt_json_enter(open: *mut u8, value: *mut u8);
```

Adds an object to `open`, the array of those whose text has not ended. When it is one of them the value holds itself, and
it throws `TypeError` `ERR_JSON_CYCLE`.

### `rt_json_leave`

```rust
extern "C" fn rt_json_leave(open: *mut u8);
```

Takes the last object out of `open`.

### `rt_json_bigint_fail`

```rust
extern "C-unwind" fn rt_json_bigint_fail();
```

Throws the `TypeError` `ERR_JSON_BIGINT` of a `bigint` that `JSON.stringify` meets.

### `rt_json_indent`

```rust
extern "C-unwind" fn rt_json_indent(text: *mut u8, indent: *mut u8, region: u8) -> *mut u8;
```

The JSON `text`, which is in one line, with a line for each entry, `indent` once for each level and a space after each key.

### `rt_dynamic_keys`

```rust
extern "C" fn rt_dynamic_keys(value: *mut u8) -> *mut u8;
```

The array of the keys of a dynamic object, or null for any other object. Only the runtime writes to it.

### `rt_dynamic_values`

```rust
extern "C" fn rt_dynamic_values(value: *mut u8) -> *mut u8;
```

The array of its values, in the order of the keys, or null for any other object.

### `rt_dynamic_find`

```rust
extern "C" fn rt_dynamic_find(value: *mut u8, key: *mut u8) -> i64;
```

The place of `key` among the keys of a dynamic object: −1 when it does not have it, and −2 for any other object.

### `rt_list_length`

```rust
extern "C" fn rt_list_length(value: *mut u8) -> i64;
```

The number of elements of `value`, an array or a tuple; −1 for any other object.

### `rt_unknown_list`

```rust
extern "C-unwind" fn rt_unknown_list(value: *mut u8) -> *mut u8;
```

The elements of an array or a tuple as an array of `unknown`: `value` itself when it is one, and else a new one. Any other
object throws `TypeError` `ERR_BAD_CAST`.

### `rt_math_acos`

```rust
extern "C" fn rt_math_acos(x: f64) -> f64;
```

The arc cosine.

### `rt_math_acosh`

```rust
extern "C" fn rt_math_acosh(x: f64) -> f64;
```

The inverse hyperbolic cosine.

### `rt_math_asin`

```rust
extern "C" fn rt_math_asin(x: f64) -> f64;
```

The arc sine.

### `rt_math_asinh`

```rust
extern "C" fn rt_math_asinh(x: f64) -> f64;
```

The inverse hyperbolic sine.

### `rt_math_atan`

```rust
extern "C" fn rt_math_atan(x: f64) -> f64;
```

The arc tangent.

### `rt_math_atan2`

```rust
extern "C" fn rt_math_atan2(y: f64, x: f64) -> f64;
```

The angle of the point `(x, y)`.

### `rt_math_atanh`

```rust
extern "C" fn rt_math_atanh(x: f64) -> f64;
```

The inverse hyperbolic tangent.

### `rt_math_cbrt`

```rust
extern "C" fn rt_math_cbrt(x: f64) -> f64;
```

The cube root.

### `rt_math_clz32`

```rust
extern "C" fn rt_math_clz32(x: f64) -> i32;
```

How many zeros the `ToUint32` of `x` starts with.

### `rt_math_cos`

```rust
extern "C" fn rt_math_cos(x: f64) -> f64;
```

The cosine.

### `rt_math_cosh`

```rust
extern "C" fn rt_math_cosh(x: f64) -> f64;
```

The hyperbolic cosine.

### `rt_math_exp`

```rust
extern "C" fn rt_math_exp(x: f64) -> f64;
```

`e` to the power of the argument.

### `rt_math_expm1`

```rust
extern "C" fn rt_math_expm1(x: f64) -> f64;
```

`e` to the power of the argument, minus 1.

### `rt_math_f16round`

```rust
extern "C" fn rt_math_f16round(x: f64) -> f64;
```

The nearest number of 16 bits, a tie going to the even one.

### `rt_math_hypot`

```rust
extern "C" fn rt_math_hypot(x: f64, y: f64) -> f64;
```

The square root of `x * x + y * y`, without overflow.

### `rt_math_log`

```rust
extern "C" fn rt_math_log(x: f64) -> f64;
```

The natural logarithm.

### `rt_math_log10`

```rust
extern "C" fn rt_math_log10(x: f64) -> f64;
```

The logarithm in base 10.

### `rt_math_log1p`

```rust
extern "C" fn rt_math_log1p(x: f64) -> f64;
```

The natural logarithm of 1 plus the argument.

### `rt_math_log2`

```rust
extern "C" fn rt_math_log2(x: f64) -> f64;
```

The logarithm in base 2.

### `rt_math_random`

```rust
extern "C" fn rt_math_random() -> f64;
```

A number from 0 up to 1. Each core has its own generator, with a seed of the operating system.

### `rt_math_sin`

```rust
extern "C" fn rt_math_sin(x: f64) -> f64;
```

The sine.

### `rt_math_sinh`

```rust
extern "C" fn rt_math_sinh(x: f64) -> f64;
```

The hyperbolic sine.

### `rt_math_tan`

```rust
extern "C" fn rt_math_tan(x: f64) -> f64;
```

The tangent.

### `rt_math_tanh`

```rust
extern "C" fn rt_math_tanh(x: f64) -> f64;
```

The hyperbolic tangent.

### `rt_bytes_resize`

```rust
extern "C" fn rt_bytes_resize(bytes: *mut u8, length: i64);
```

Changes the length of an array of `u8` up to its capacity; the bytes it adds are zero. Here and in the functions that
follow, `bytes` is the array of an `ArrayBuffer`, a place is in bytes and inside its length, and `element` is the number of
a typed array class (`contracts/layouts.md`).

### `rt_bytes_take`

```rust
extern "C-unwind" fn rt_bytes_take(to: *mut u8, from: *mut u8);
```

Gives the bytes of `from` to `to`, an array with a capacity of 0, and leaves `from` with none. It copies them only when
`from` is in an arena and `to` is not.

### `rt_bytes_copy`

```rust
extern "C" fn rt_bytes_copy(to: *mut u8, at: i64, from: *mut u8, start: i64, length: i64);
```

Copies `length` bytes of `from` from `start` on to the place `at` of `to`. The ranges can overlap.

### `rt_bytes_sort`

```rust
extern "C" fn rt_bytes_sort(bytes: *mut u8, element: u32, start: i64, end: i64);
```

Orders the elements from `start` to `end`: the lowest first, −0 before 0, and every `NaN` at the end.

### `rt_bytes_get_number`

```rust
extern "C" fn rt_bytes_get_number(bytes: *mut u8, element: u32, at: i64, little: u8) -> f64;
```

The number at `at`, which needs no alignment. The most significant byte is the first when `little` is 0.

### `rt_bytes_set_number`

```rust
extern "C" fn rt_bytes_set_number(bytes: *mut u8, element: u32, at: i64, value: f64, little: u8);
```

Writes `value` at `at` as ECMAScript turns it into the type of `element`.

### `rt_bytes_get_bigint`

```rust
extern "C-unwind" fn rt_bytes_get_bigint(bytes: *mut u8, element: u32, at: i64, little: u8, region: u8) -> u64;
```

The `bigint` of the 64 bits at `at`, with a sign when `element` is `BigInt64Array`.

### `rt_bytes_set_bigint`

```rust
extern "C" fn rt_bytes_set_bigint(bytes: *mut u8, at: i64, value: u64, little: u8);
```

Writes the low 64 bits of the `bigint` `value` at `at`.

### `rt_bytes_to_base64`

```rust
extern "C-unwind" fn rt_bytes_to_base64(bytes: *mut u8, start: i64, end: i64, url: u8, pad: u8, region: u8) -> *mut u8;
```

The base64 of the bytes from `start` to `end`, with `-` and `_` when `url` is 1 and with its padding when `pad` is 1.

### `rt_bytes_to_hex`

```rust
extern "C-unwind" fn rt_bytes_to_hex(bytes: *mut u8, start: i64, end: i64, region: u8) -> *mut u8;
```

The hexadecimal of the bytes from `start` to `end`, in lower case.

### `rt_bytes_from_base64`

```rust
extern "C" fn rt_bytes_from_base64(bytes: *mut u8, text: *mut u8, url: u8, last: u32) -> i64;
```

`FromBase64` of ECMAScript: fills `bytes`, whose length is 0, up to its capacity. `last` says what to do with a last group
that is not whole: 0 `"loose"`, 1 `"strict"`, 2 `"stop-before-partial"`. The result is how many characters it read, or
`!read` when what follows them is not base64. The bytes before the error are written in both cases.

### `rt_bytes_from_hex`

```rust
extern "C" fn rt_bytes_from_hex(bytes: *mut u8, text: *mut u8) -> i64;
```

`FromHex` of ECMAScript, with the result of `rt_bytes_from_base64`.

### `rt_bigint_binary`

```rust
extern "C-unwind" fn rt_bigint_binary(op: u32, a: u64, b: u64, region: u8) -> u64;
```

`a op b` on `bigint` values. The operators are, from 0: `+`, `-`, `*`, `/`, `%`, `**`, `&`, `|`, `^`, `<<` and `>>`.
Dividing by zero throws `RangeError` `ERR_DIV_ZERO`; a result over 2^20 bits or a negative exponent, `RangeError`
`ERR_BIGINT_RANGE`.

### `rt_bigint_unary`

```rust
extern "C-unwind" fn rt_bigint_unary(op: u32, bits: u64, a: u64, region: u8) -> u64;
```

`-a` (0), `~a` (1), `BigInt.asIntN(bits, a)` (2) and `BigInt.asUintN(bits, a)` (3). More bits than 2^53 − 1 throw
`RangeError` `ERR_BIGINT_RANGE`.

### `rt_bigint_compare`

```rust
extern "C" fn rt_bigint_compare(a: u64, b: u64) -> i32;
```

The order of two `bigint` values: −1, 0 or 1.

### `rt_bigint_compare_number`

```rust
extern "C" fn rt_bigint_compare_number(a: u64, number: f64) -> f64;
```

The order of a `bigint` and a number by their mathematical values: −1, 0 or 1, and a `NaN` when the number is one.

### `rt_bigint_from_number`

```rust
extern "C-unwind" fn rt_bigint_from_number(number: f64, region: u8) -> u64;
```

`BigInt(number)`. A number with decimals, a `NaN` or an infinity throws `RangeError` `ERR_NOT_INTEGER`.

### `rt_bigint_from_string`

```rust
extern "C-unwind" fn rt_bigint_from_string(text: *mut u8, region: u8) -> u64;
```

`BigInt(text)`. A text that is no integer throws `SyntaxError` `ERR_BIGINT_SYNTAX`; one of more than 2^20 bits,
`RangeError` `ERR_BIGINT_RANGE`.

### `rt_bigint_to_number`

```rust
extern "C" fn rt_bigint_to_number(a: u64) -> f64;
```

`Number(a)`, rounded to the nearest number and to the even one of two as near.

### `rt_value_is_array`

```rust
extern "C" fn rt_value_is_array(value: *mut u8) -> u8;
```

1 when the object `value` is an array or a tuple of the program.

### `rt_object_freeze`

```rust
extern "C" fn rt_object_freeze(value: *mut u8);
```

Sets the flag `FROZEN` of the header of the object `value`. One in read-only memory stays as it is.

### `rt_object_is_frozen`

```rust
extern "C" fn rt_object_is_frozen(value: *mut u8) -> u8;
```

1 when `value` has the flag `FROZEN` or is in read-only memory.

### `rt_bigint_to_string`

```rust
extern "C-unwind" fn rt_bigint_to_string(a: u64, radix: u32, region: u8) -> *mut u8;
```

`a.toString(radix)`. A radix outside 2 to 36 throws `RangeError` `ERR_RADIX`.

### `rt_throw`

```rust
extern "C-unwind" fn rt_throw(error: *mut u8) -> !;
```

Starts unwinding with an error object. Without a frame that catches it, the process ends with code 1.

### `rt_catch`

```rust
extern "C" fn rt_catch(exception: *mut u8) -> *mut u8;
```

The first call of the landing pad of a `catch`: takes the exception the unwinder passed in the first register, ends its
flight and gives the error. A `finally` that goes on unwinding calls `_Unwind_Resume` with the exception instead.

### `rt_personality`

```rust
extern "C" fn rt_personality(version: i32, actions: i32, class: u64, exception: *mut u8, context: *mut u8) -> i32;
```

The personality routine (005). It reads the tables of the function in the format of GCC and LLVM, with landing pads
relative to the start of the function. An action with a type is a `catch`, which takes every rt exception and no foreign
one; an action without a type, or no action, is a `finally`. The landing pad gets the exception in the first register and 1
for a `catch` or 0 for a `finally` in the second.

### `rt_error_capture`

```rust
extern "C" fn rt_error_capture(error: *mut u8);
```

Records the return addresses of the calls of compiled code under way in a new error, up to `rt_error_stack_limit`, by
walking the frame pointers (005 FR-007). The errors the runtime makes have theirs already.

### `rt_error_stack`

```rust
extern "C-unwind" fn rt_error_stack(error: *mut u8) -> *mut u8;
```

`error.stack`: the string of 005 `contracts/stack-format.md`. The error keeps it from the first call on (005 FR-008).

### `rt_error_stack_limit`

```rust
extern "C" fn rt_error_stack_limit() -> i32;
```

`Error.stackTraceLimit` of the core, 32 until something sets it.

### `rt_error_set_stack_limit`

```rust
extern "C" fn rt_error_set_stack_limit(limit: i32);
```

Sets `Error.stackTraceLimit` for the errors made from then on in the core. A negative limit is 0.

### `rt_need_preempt`

```rust
extern "C" fn rt_need_preempt() -> bool;
```

The engine's preemption flag (002 FR-019). `rt-engine` defines the symbol and every rt program links it; `rt-abi` lists
it in the ABI without defining it again (D-057).

### `rt_preempt_yield`

```rust
extern "C-unwind" fn rt_preempt_yield();
```

Yields a synchronous task to the reactor (009).

### `rt_promise_new`

```rust
extern "C-unwind" fn rt_promise_new(type_id: u32, region: u8) -> *mut u8;
```

Creates a pending promise of a registered type, in the region the escape analysis chose (008).

### `rt_promise_resolve`

```rust
extern "C" fn rt_promise_resolve(promise: *mut u8, value: *const u8);
```

Fulfills the promise with the value at `value` and queues its continuations as microtasks, in the order they were
registered. A promise that is settled stays as it is.

### `rt_promise_reject`

```rust
extern "C" fn rt_promise_reject(promise: *mut u8, error: *mut u8);
```

Rejects the promise and queues its continuations in the same way. When the microtasks of the core are done, a rejection
without a handler goes once to the function that the runtime gives to `rejection::set_report` (005 FR-015).

### `rt_promise_adopt`

```rust
extern "C" fn rt_promise_adopt(promise: *mut u8, followers: *mut u8);
```

Makes a pending promise stand for an object of the program with a `then` (009 FR-019). `followers` lists what follows
it; `std/lang/promise.ts` settles them at the same time as the promise.

### `rt_promise_followers`

```rust
extern "C" fn rt_promise_followers(promise: *mut u8) -> *mut u8;
```

The list given to `rt_promise_adopt`, or null when the promise is settled or stands for no object. Whoever asks for it
follows the promise, so its rejection has a handler.

### `rt_await`

```rust
extern "C-unwind" fn rt_await(state: *mut u8, promise: *mut u8, resume: extern "C-unwind" fn(*mut u8));
```

Runs `resume(state)` in a microtask once the promise is settled, also when it is already. It runs in
the arena of the state, or without one when the state is in the heap. When the arena of the
state ends before, for example because the request was cancelled, nothing runs.

### `rt_microtask_enqueue`

```rust
extern "C" fn rt_microtask_enqueue(f: extern "C-unwind" fn(*mut u8), env: *mut u8);
```

Queues `f(env)` on the current core. It runs in the arena of `env`, or without one when `env` is null or in
the heap, and it does not run when the arena of `env` ends before.

### `rt_checked_cast_fail`

```rust
extern "C-unwind" fn rt_checked_cast_fail(expected_type: u32, actual_type: u32) -> !;
```

Throws `TypeError` `ERR_BAD_CAST`.

### `rt_null_assertion_fail`

```rust
extern "C-unwind" fn rt_null_assertion_fail() -> !;
```

Throws `TypeError` `ERR_NULL_ASSERTION`.

### `rt_overflow_fail`

```rust
extern "C-unwind" fn rt_overflow_fail() -> !;
```

Throws `RangeError` `ERR_INT_OVERFLOW`.

### `rt_stack_check`

```rust
extern "C-unwind" fn rt_stack_check();
```

Throws `RangeError` `ERR_STACK_OVERFLOW` when less than 64 KiB of the stack of the core remain (005 FR-018).

### `rt_div_zero_fail`

```rust
extern "C-unwind" fn rt_div_zero_fail() -> !;
```

Throws `RangeError` `ERR_DIV_ZERO`, for an integer division or remainder by zero.

### `rt_index_gap_fail`

```rust
extern "C-unwind" fn rt_index_gap_fail(index: i64, length: i64) -> !;
```

Throws `RangeError` `ERR_INDEX_GAP`.

### `rt_tdz_fail`

```rust
extern "C-unwind" fn rt_tdz_fail(name: *mut u8) -> !;
```

Throws `ReferenceError` `ERR_TDZ`; `name` is a string with the name of the binding.

### `rt_cast_fail`

```rust
extern "C-unwind" fn rt_cast_fail(expected: *mut u8) -> !;
```

Throws `TypeError` `ERR_BAD_CAST`, for a cast to some members of a union; `expected` is a string with the type.

### `rt_property_type_fail`

```rust
extern "C-unwind" fn rt_property_type_fail(name: *mut u8) -> !;
```

Throws `TypeError` `ERR_BAD_CAST`; `name` is a string with the name of a property that holds a value its type does not
admit. It is empty when nothing is known of the object.

### `rt_arena_violation`

```rust
extern "C" fn rt_arena_violation(object_type: u32, value_type: u32) -> !;
```

Ends the process with code 134 and the types of the heap object and of the arena object (008 FR-006, 011 FR-016).
