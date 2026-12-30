# Contract: `decimal`

The entry points of `rt-abi` for the arithmetic of `decimal` (FR-013, 022 FR-004), under the rules of `api-rt-abi.md`. A
value travels as its two words of 64 bits, the low one first, and a result of two words is in the two registers of a C
structure of that size, which is `Words` here. A mode is its place in `half-even`, `half-up`, `half-down`, `up`, `down`,
`ceil` and `floor`. A result that needs more than 28 digits and a `scale` that is not one of 0 to 28 throw `RangeError`
`ERR_DECIMAL_RANGE`.

### `rt_decimal_add`

```rust
extern "C-unwind" fn rt_decimal_add(a: u64, a_high: u64, b: u64, b_high: u64) -> Words;
```

`a + b`, with the greater of both scales less the zeros at the end that do not fit.

### `rt_decimal_multiply`

```rust
extern "C-unwind" fn rt_decimal_multiply(a: u64, a_high: u64, b: u64, b_high: u64) -> Words;
```

`a × b`, whose scale is the sum of both less the zeros at the end that do not fit.

### `rt_decimal_divide`

```rust
extern "C-unwind" fn rt_decimal_divide(a: u64, a_high: u64, b: u64, b_high: u64, scale: i32, mode: i32) -> Words;
```

`a / b` rounded to `scale` digits after the point. With a `scale` below 0 it has as many as fit, and no zeros at the
end. A `b` of 0 throws `RangeError` `ERR_DIV_ZERO`.

### `rt_decimal_remainder`

```rust
extern "C-unwind" fn rt_decimal_remainder(a: u64, a_high: u64, b: u64, b_high: u64) -> Words;
```

What `a / b` rounded towards zero leaves, with the sign of `a`. A `b` of 0 throws `RangeError` `ERR_DIV_ZERO`.

### `rt_decimal_round`

```rust
extern "C-unwind" fn rt_decimal_round(a: u64, a_high: u64, scale: i32, mode: i32) -> Words;
```

`a` rounded to `scale` digits after the point; `a` itself when it has no more.

### `rt_decimal_with_scale`

```rust
extern "C-unwind" fn rt_decimal_with_scale(a: u64, a_high: u64, scale: i32) -> Words;
```

`a` with `scale` digits after the point; an error when it needs more.

### `rt_decimal_negate`

```rust
extern "C" fn rt_decimal_negate(a: u64, a_high: u64) -> Words;
```

`-a`.

### `rt_decimal_compare`

```rust
extern "C" fn rt_decimal_compare(a: u64, a_high: u64, b: u64, b_high: u64) -> i32;
```

The order of two values: −1, 0 or 1.

### `rt_decimal_scale`

```rust
extern "C" fn rt_decimal_scale(a: u64, a_high: u64) -> i32;
```

How many digits `a` has after the point.

### `rt_decimal_parse`

```rust
extern "C-unwind" fn rt_decimal_parse(text: *mut u8) -> Words;
```

The value of a text, with the scale it is written with. A text that is no number throws `SyntaxError` `ERR_NUM_PARSE`.

### `rt_decimal_from_long`

```rust
extern "C" fn rt_decimal_from_long(integer: i64) -> Words;
```

The value of an integer, with scale 0.

### `rt_decimal_from_number`

```rust
extern "C-unwind" fn rt_decimal_from_number(number: f64, scale: i32, mode: i32) -> Words;
```

The exact value of `number` rounded to `scale` digits after the point. A `NaN` or an infinity throws `RangeError`
`ERR_NOT_FINITE`.

### `rt_decimal_to_long`

```rust
extern "C-unwind" fn rt_decimal_to_long(a: u64, a_high: u64, mode: i32) -> i64;
```

`a` rounded to an integer; `RangeError` `ERR_INT_RANGE` when an `i64` does not hold it.

### `rt_decimal_to_number`

```rust
extern "C" fn rt_decimal_to_number(a: u64, a_high: u64) -> f64;
```

The number nearest to `a`.

### `rt_decimal_to_string`

```rust
extern "C-unwind" fn rt_decimal_to_string(a: u64, a_high: u64, region: u8) -> *mut u8;
```

The digits of `a`, all those after the point included, with no exponent.
