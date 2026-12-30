# Contract: numbers, dates and locales of the C ABI of `rt-abi`

The entry points of `rt-abi` for `Number`, `Math`, `Date` and `Intl`, under the rules of `api-rt-abi.md`.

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

### `rt_intl_resolve`

```rust
extern "C-unwind" fn rt_intl_resolve(kind: i32, locales: *mut u8, options: *mut u8, region: u8) -> *mut u8;
```

The options of a formatter of `Intl`, completed as ECMA-402 says (019 FR-014). `kind` is the number of its constructor
and a space ends each tag of `locales`. What it does not take throws `RangeError` or `TypeError` `ERR_INTL_VALUE`.

### `rt_intl_values`

```rust
extern "C-unwind" fn rt_intl_values(about: i32, texts: *mut u8, options: *mut u8, region: u8) -> *mut u8;
```

The canonical tags of `texts` when `about` is 0, those with texts in the program when it is 1, and the values of the
option that `texts` names when it is 2. Each has a space at its end.

### `rt_intl_ask`

```rust
extern "C-unwind" fn rt_intl_ask(kind: i32, resolved: *mut u8, question: *mut u8, region: u8) -> *mut u8;
```

What the formatter with the options `resolved` answers: the parts of a value, a range, a category of plural, a name.

### `rt_intl_number`

```rust
extern "C-unwind" fn rt_intl_number(resolved: *mut u8, value: f64, region: u8) -> *mut u8;
```

The text of a number.

### `rt_intl_date`

```rust
extern "C-unwind" fn rt_intl_date(kind: i32, resolved: *mut u8, time: i64, region: u8) -> *mut u8;
```

The text of an instant, in milliseconds since the epoch.

### `rt_intl_compare`

```rust
extern "C" fn rt_intl_compare(resolved: *mut u8, a: *mut u8, b: *mut u8) -> i32;
```

The order of two texts for a collator: -1, 0 or 1.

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

A number from 0 up to 1, with 53 bits. Each core has its own xoshiro256** generator, with a seed of the operating system (JD-013).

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
