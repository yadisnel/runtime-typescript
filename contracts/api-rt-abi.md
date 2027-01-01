# Contract: runtime functions called by generated code

All are C symbols of `crates/rt-abi`, called with the C convention of the platform. The ones declared
`extern "C-unwind"` can throw: an exception leaves them as it leaves a compiled function. The others never do.

A `region` is 0 for the heap and 1 for the current arena; without an arena, 1 is the heap too. A pointer parameter is a
live object of the kind the text names. When a function that allocates finds no memory after a full collection, it throws
`RangeError` `ERR_OUT_OF_MEMORY` in a request and ends the process with code 137 outside one.

An index or a count is a number turned into an integer as ECMAScript does (`ToIntegerOrInfinity`) and held in an `i64`: an
infinity is the greatest or the least `i64`, and so is the end of a call that gives none. The functions that make a string
from one string give that same string when it is the result and lives long enough for `region`. A function that reads an
index may build the index of the string in the heap, which can run a collection.

These have their own contract, with the rules above: [strings](api-rt-abi-strings.md),
[numbers, dates and locales](api-rt-abi-numbers.md), [`rt:text`](api-rt-abi-text.md), [`rt:bytes`](api-rt-abi-bytes.md),
[symbols](api-rt-abi-symbols.md), [the hashes of keys](api-rt-abi-hashes.md), [`rt:time`](api-rt-abi-time.md),
[promises and turns](api-rt-abi-turns.md), [the global scope](api-rt-abi-globals.md),
[the calls to the native modules](api-rt-abi-calls.md), [the process](api-process.md),
[the tests](api-test-process.md) and
[the calls to Rust and C](ffi-calls.md): `rt_ffi_text`, `rt_ffi_bytes`, `rt_ffi_throw`,
`rt_ffi_start`, `rt_ffi_wait` and `rt_ffi_finish`, since the version 16 of the ABI.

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

Allocates an object that will hold `held`: in the current arena when `held` is in an arena or in the frame of a
function, whose fields may point to one, and else in the heap. `held` can be any word: `null`, `undefined` and a small
`bigint` are in none of them.

### `rt_alloc_array`

```rust
extern "C-unwind" fn rt_alloc_array(type_id: u32, elem_type: u32, elem_size: u32, capacity: i64, region: u8) -> *mut u8;
```

Allocates an empty array of the type `type_id` with room for `capacity` elements: 3 for the arrays of strings, and the id
of the program for the others (`contracts/program-object.md`). `elem_type` is the type id whose pointer map describes one
element (`contracts/layouts.md`). With a capacity of 0 there is no buffer.

### `rt_array_grow`

```rust
extern "C-unwind" fn rt_array_grow(array: *mut u8, elem_type: u32, elem_size: u32, min_capacity: i64);
```

Gives an array a buffer for `min_capacity` elements or more, at least double the one it has, and copies the elements in
use. An array that has the room stays as it is.

### `rt_constant_copy`

```rust
extern "C-unwind" fn rt_constant_copy(constant: *mut u8, map: *mut u8) -> *mut u8;
```

Makes the objects of a constant again in the heap and gives the first one. `map` is an array of 32-bit words:
the number of objects; for each object, where it starts in the constant and its bytes; and for each pointer from one of them
to another, the number of the object that holds it, its place there, the number of the object it points to and the
distance from the start of that object. The strings and the large `bigint`s stay in the constant, because nothing writes them.

### `rt_comptime_read`

```rust
extern "C-unwind" fn rt_comptime_read(path: *mut u8, form: i32, region: u8) -> *mut u8;
```

What `rt:comptime` reads while a build runs a call of `comptime`: the text of the file at `path` when `form` is
0, the names in the folder there with a `/` between them when it is 1, and the bytes of the file in base64 when it is 2. In
any other program it throws an `Error` with the code `ERR_NOT_COMPTIME`.

### `rt_array_kept`

```rust
extern "C-unwind" fn rt_array_kept(array: *mut u8) -> *mut u8;
```

Gives `array` when it is in the heap, and a copy of it there when it is in an arena. Its elements are in no arena. A
function whose rest parameter lives as long as the core passes it through here (`contracts/escape-rules.md`).

### `rt_write_barrier`

```rust
extern "C" fn rt_write_barrier(object: *mut u8, field: *mut *mut u8, value: *mut u8);
```

Runs before `value` is stored at `field` of `object`, in every build; it does not store it. For an element, `object` is the
array and `field` the slot in its buffer. It marks the card of an old object that gets a young one, tells an incremental
mark what was stored, and ends the process when an arena pointer would enter the heap. The stores that fill a
new object need no barrier until the next call of this contract that can allocate.

### `rt_json_parse`

```rust
extern "C-unwind" fn rt_json_parse(text: *mut u8, made: *mut u8);
```

`JSON.parse(text)`: adds the value to `made`, an empty array of `unknown` in the heap. Its objects are dynamic objects
(`contracts/layouts.md`) and its arrays, arrays of `unknown`. A text that is not JSON throws `SyntaxError` with the line
and the column in its message, and the codes: `ERR_JSON_SYNTAX`, `ERR_JSON_DEPTH`.

### `rt_json_element`

```rust
extern "C-unwind" fn rt_json_element(value: *mut u8, at: i64, made: *mut u8);
```

Adds to `made`, an array of `unknown` in the region of `value`, the element that `value`, an array or a tuple, has at
`at` when it is called: `undefined` past its end and for any other object.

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

The elements of an array or a tuple as an array of `unknown`: `value` itself when it is one, and else a new one
that has `LOCKED`. Any other object throws `TypeError` `ERR_BAD_CAST`.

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

### `rt_bigint_compare_string`

```rust
extern "C" fn rt_bigint_compare_string(a: u64, text: *const u8) -> f64;
```

The order of a `bigint` and the integer that a string is, as `BigInt(text)` reads it: −1, 0 or 1, and a `NaN` when it is
none.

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

### `rt_bigint_low`

```rust
extern "C" fn rt_bigint_low(a: u64) -> i64;
```

The low 64 bits of `a` in two's complement.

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

### `rt_object_is_made`

```rust
extern "C" fn rt_object_is_made(value: *mut u8) -> u8;
```

1 when the object `value` is of a type of the program, whose ids start at 256.

### `rt_array_lock`

```rust
extern "C" fn rt_array_lock(array: *mut u8);
```

Sets the flag `LOCKED` of the header of `array`, a copy that the program takes for the original. `Object.isFrozen` does
not see it.

### `rt_array_write_check`

```rust
extern "C-unwind" fn rt_array_write_check(array: *mut u8) -> *mut u8;
```

`array`, unless its header has `LOCKED`, which throws `TypeError` `ERR_BAD_CAST`. Compiled code calls it before a write
into an array of a type that the program makes such copies of.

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

The personality routine. It reads the tables of the function in the format of GCC and LLVM, with landing pads
relative to the start of the function. An action with a type is a `catch`, which takes every rt exception and no foreign
one; an action without a type, or no action, is a `finally`. The landing pad gets the exception in the first register and 1
for a `catch` or 0 for a `finally` in the second.

### `rt_error_capture`

```rust
extern "C" fn rt_error_capture(error: *mut u8);
```

Records the return addresses of the calls of compiled code under way in a new error, up to `rt_error_stack_limit`, by
walking the frame pointers. The errors the runtime makes have theirs already.

### `rt_error_suppress`

```rust
extern "C-unwind" fn rt_error_suppress(error: *mut u8, suppressed: *mut u8) -> *mut u8;
```

The `SuppressedError` of `error`, which the end of a `using` threw while `suppressed` left its block.

### `rt_error_stack`

```rust
extern "C-unwind" fn rt_error_stack(error: *mut u8) -> *mut u8;
```

`error.stack`: the string of `stack-format.md`. The error keeps it from the first call on.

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

Throws `RangeError` `ERR_STACK_OVERFLOW` when less than 64 KiB of the stack of the core remain.

### `rt_debugger_attached`

```rust
extern "C" fn rt_debugger_attached() -> bool;
```

Whether a debugger traces the process: the `TracerPid` of `/proc/self/status` is another number than 0. Each call reads
the file, because a debugger can attach later. It is `false` when the file cannot be read, when the debugger is outside
the PID namespace of the process, and on another system than Linux. Since the version 35 of the ABI.

### `rt_div_zero_fail`

```rust
extern "C-unwind" fn rt_div_zero_fail() -> !;
```

Throws `RangeError` `ERR_DIV_ZERO`, for an integer division or remainder by zero.

### `rt_index_gap_fail`

```rust
extern "C-unwind" fn rt_index_gap_fail(index: f64, length: i64) -> !;
```

Throws `RangeError` `ERR_INDEX_GAP`. The `index` is the number that the program gave, which may be no whole number.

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

### `rt_group_fail`

```rust
extern "C-unwind" fn rt_group_fail(group: i64) -> !;
```

Throws `TypeError` `ERR_BAD_CAST`, for a group of a match that took no part in it where a text is asked for (JD-057).
The message has the number of the group; `group` is negative when the code does not know it.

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

Ends the process with code 134 and the types of the heap object and of the arena object.
