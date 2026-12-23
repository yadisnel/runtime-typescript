# Contract: runtime functions of `rt:text`

The entry points that the native half of `rt:text` (025) calls. The conventions, the `region` parameter and the errors of
memory are those of [the other runtime functions](api-rt-abi.md).

### `rt_text_segments`

```rust
extern "C-unwind" fn rt_text_segments(s: *mut u8, granularity: i32, region: u8) -> *mut u8;
```

The segments of `s` (UAX #29) in an array of strings: the extended grapheme clusters when `granularity` is 0, the words
and what is between them when it is 1, the sentences when it is 2. `rt:text` (025) calls it, and so does
`Intl.Segmenter` (019).

### `rt_text_is_word`

```rust
extern "C" fn rt_text_is_word(s: *mut u8) -> i32;
```

1 when `s`, one of the words of `rt_text_segments`, is a word: it has a letter, a digit, a sign of a script without
spaces, or two `_`. 0 when it is what is between two words.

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

### `rt_regex_known`

```rust
extern "C" fn rt_regex_known(source: *mut u8, flags: *mut u8, tables: *mut u8);
```

Keeps in this core the pattern `source` with the flags `flags`, whose automaton the compiler made. `tables` is the
address of a constant: an immortal header, the length in 8 bytes and the bytes, which each search reads in place. A
template of `re` calls it the first time it runs in a core.

### `rt_regex_names`

```rust
extern "C-unwind" fn rt_regex_names(source: *mut u8, flags: *mut u8, region: u8) -> *mut u8;
```

The name of each group of the pattern `source` with the flags `flags`, in an array of strings; empty for a group without
one. `Regex` of `rt:text` calls it and the four that follow (025). A pattern is its two strings: each core keeps the last
128 that it compiled, besides those of `rt_regex_known`. It throws `SyntaxError` `ERR_REGEX_SYNTAX` when it is no
pattern, as the four do.

### `rt_regex_test`

```rust
extern "C-unwind" fn rt_regex_test(source: *mut u8, flags: *mut u8, s: *mut u8) -> i64;
```

2 when the pattern matches somewhere in `s`, and 1 when it does not. This function and the three that follow throw
`RangeError` `ERR_REGEX_STEPS` when a pattern without an automaton takes too many steps (056 FR-009).

### `rt_regex_matches`

```rust
extern "C-unwind" fn rt_regex_matches(source: *mut u8, flags: *mut u8, s: *mut u8, from: i64, most: i64, region: u8) -> *mut u8;
```

The first `most` matches of `s` from the UTF-16 unit `from` on, or all of them when `most` is negative, in an array of
numbers: the two ends of each match and then those of each of its groups, -1 for a group that took no part.

### `rt_regex_split`

```rust
extern "C-unwind" fn rt_regex_split(source: *mut u8, flags: *mut u8, s: *mut u8, limit: i64, region: u8) -> *mut u8;
```

The first `limit` pieces of `s` between the matches, or all of them when `limit` is negative, as the two ends of each
one. The groups of a match follow the piece before it, -1 for one that took no part. The flag `y` changes nothing.

### `rt_regex_replace`

```rust
extern "C-unwind" fn rt_regex_replace(source: *mut u8, flags: *mut u8, s: *mut u8, by: *mut u8, from: i64, all: u8, region: u8) -> *mut u8;
```

`s` with `by` in place of its first match from the UTF-16 unit `from` on, or of all of them when `all` is not 0. `$1`,
`$<name>`, `$&` and the others are those of `String.prototype.replace`. It throws `RangeError` `ERR_STRING_TOO_LONG` as every function that makes a
string.

### `rt_regex_escape`

```rust
extern "C-unwind" fn rt_regex_escape(s: *mut u8, region: u8) -> *mut u8;
```

`RegExp.escape(s)` (019).

### `rt_regex_source`

```rust
extern "C-unwind" fn rt_regex_source(source: *mut u8, region: u8) -> *mut u8;
```

The pattern `source` as it can be between two slashes, which is the `source` of a `RegExp` (019).

### `rt_match_list`

```rust
extern "C-unwind" fn rt_match_list(list: *mut u8, record: *mut u8, region: u8) -> *mut u8;
```

What `RegExp.prototype.exec` gives: an array with the elements of `list`, which nothing uses after the call, and the
object `record`, with the properties that an array lacks (`layouts.md`).

### `rt_group_place`

```rust
unsafe extern "C" fn rt_group_place(list: *mut u8, at: i64) -> i64;
```

Gives `at` when `list` is the array of a match, whose places are the numbers of the groups, and -1 for any other array,
as the one that `slice` gives. `rt_group_fail` takes the result.

### `rt_match_record`

```rust
extern "C" fn rt_match_record(list: *mut u8) -> *mut u8;
```

The object that `rt_match_list` put behind `list`, or null for any other array.
