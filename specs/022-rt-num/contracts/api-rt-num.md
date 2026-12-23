# Contract: `rt:num`

Exports of `rt:num`. `IntType` is `i32 | i64 | u8 | u32 | u64`, and `NumType` adds `f32` and `f64`. `NumSource` is
`number | i64 | u64 | bigint | string`, and `IntSource` is the same without `string`: an `i64` and a `u64` do not
widen to `number` (004). `RoundingMode` is `"half-even" | "half-up" | "half-down" | "up" | "down" | "ceil" | "floor"`.
`NumError` is `SyntaxError | RangeError`, with its `code` and its `message`.

### `i32`

```ts
function i32(value: NumSource): i32;
```

Converts explicitly: floats are truncated toward zero; a value out of range throws `RangeError` `ERR_INT_RANGE`; `NaN`
and infinities throw `ERR_NOT_FINITE`; a string is a decimal number with a sign, a point and an exponent or without
them, and every digit of a string without an exponent counts. Any other string throws `SyntaxError` `ERR_NUM_PARSE`.

### `i64`

```ts
function i64(value: NumSource): i64;
```

Converts explicitly: floats are truncated toward zero; a value out of range throws `RangeError` `ERR_INT_RANGE`; `NaN`
and infinities throw `ERR_NOT_FINITE`; a string is a decimal number with a sign, a point and an exponent or without
them, and every digit of a string without an exponent counts. Any other string throws `SyntaxError` `ERR_NUM_PARSE`.

### `u8`

```ts
function u8(value: NumSource): u8;
```

Converts explicitly: floats are truncated toward zero; a value out of range throws `RangeError` `ERR_INT_RANGE`; `NaN`
and infinities throw `ERR_NOT_FINITE`; a string is a decimal number with a sign, a point and an exponent or without
them, and every digit of a string without an exponent counts. Any other string throws `SyntaxError` `ERR_NUM_PARSE`.

### `u32`

```ts
function u32(value: NumSource): u32;
```

Converts explicitly: floats are truncated toward zero; a value out of range throws `RangeError` `ERR_INT_RANGE`; `NaN`
and infinities throw `ERR_NOT_FINITE`; a string is a decimal number with a sign, a point and an exponent or without
them, and every digit of a string without an exponent counts. Any other string throws `SyntaxError` `ERR_NUM_PARSE`.

### `u64`

```ts
function u64(value: NumSource): u64;
```

Converts explicitly: floats are truncated toward zero; a value out of range throws `RangeError` `ERR_INT_RANGE`; `NaN`
and infinities throw `ERR_NOT_FINITE`; a string is a decimal number with a sign, a point and an exponent or without
them, and every digit of a string without an exponent counts. Any other string throws `SyntaxError` `ERR_NUM_PARSE`.

### `f32`

```ts
function f32(value: NumSource): f32;
```

The value of the type nearest to `Number(value)`. A string that is no number gives `NaN`, as in ECMAScript.

### `f64`

```ts
function f64(value: NumSource): f64;
```

The value of the type nearest to `Number(value)`. A string that is no number gives `NaN`, as in ECMAScript.

### `i32.wrapping`

```ts
function wrapping(value: IntSource): i32;
```

The low bits of `value` without its fraction, in two's complement; 0 for `NaN` and the infinities.

### `i32.saturating`

```ts
function saturating(value: IntSource): i32;
```

`value` without its fraction, or the limit of the type nearest to it; 0 for `NaN`.

### `i32.MIN`

```ts
const MIN: i32;
```

The least `i32`.

### `i32.MAX`

```ts
const MAX: i32;
```

The greatest `i32`.

### `i32.parse`

```ts
function parse(s: string, radix?: i32): i32;
```

Strict integer parsing: optional sign, one or more digits of the radix, which is 10 when it is left out, and no
whitespace. Throws `SyntaxError` `ERR_NUM_PARSE`, `RangeError` `ERR_INT_RANGE`, and `RangeError` `ERR_RADIX` for a radix
outside 2 to 36.

### `i32.tryParse`

```ts
function tryParse(s: string, radix?: i32): Result<i32, NumError>;
```

What `parse` gives, or the error it throws as the error of the `Result` (D-011). A wrong radix throws.

### `i64.wrapping`

```ts
function wrapping(value: IntSource): i64;
```

The low bits of `value` without its fraction, in two's complement; 0 for `NaN` and the infinities.

### `i64.saturating`

```ts
function saturating(value: IntSource): i64;
```

`value` without its fraction, or the limit of the type nearest to it; 0 for `NaN`.

### `i64.MIN`

```ts
const MIN: i64;
```

The least `i64`.

### `i64.MAX`

```ts
const MAX: i64;
```

The greatest `i64`.

### `i64.parse`

```ts
function parse(s: string, radix?: i32): i64;
```

Strict integer parsing: optional sign, one or more digits of the radix, which is 10 when it is left out, and no
whitespace. Throws `SyntaxError` `ERR_NUM_PARSE`, `RangeError` `ERR_INT_RANGE`, and `RangeError` `ERR_RADIX` for a radix
outside 2 to 36.

### `i64.tryParse`

```ts
function tryParse(s: string, radix?: i32): Result<i64, NumError>;
```

What `parse` gives, or the error it throws as the error of the `Result` (D-011). A wrong radix throws.

### `u8.wrapping`

```ts
function wrapping(value: IntSource): u8;
```

The low bits of `value` without its fraction, in two's complement; 0 for `NaN` and the infinities.

### `u8.saturating`

```ts
function saturating(value: IntSource): u8;
```

`value` without its fraction, or the limit of the type nearest to it; 0 for `NaN`.

### `u8.MIN`

```ts
const MIN: u8;
```

The least `u8`.

### `u8.MAX`

```ts
const MAX: u8;
```

The greatest `u8`.

### `u8.parse`

```ts
function parse(s: string, radix?: i32): u8;
```

Strict integer parsing: optional sign, one or more digits of the radix, which is 10 when it is left out, and no
whitespace. Throws `SyntaxError` `ERR_NUM_PARSE`, `RangeError` `ERR_INT_RANGE`, and `RangeError` `ERR_RADIX` for a radix
outside 2 to 36.

### `u8.tryParse`

```ts
function tryParse(s: string, radix?: i32): Result<u8, NumError>;
```

What `parse` gives, or the error it throws as the error of the `Result` (D-011). A wrong radix throws.

### `u32.wrapping`

```ts
function wrapping(value: IntSource): u32;
```

The low bits of `value` without its fraction, in two's complement; 0 for `NaN` and the infinities.

### `u32.saturating`

```ts
function saturating(value: IntSource): u32;
```

`value` without its fraction, or the limit of the type nearest to it; 0 for `NaN`.

### `u32.MIN`

```ts
const MIN: u32;
```

The least `u32`.

### `u32.MAX`

```ts
const MAX: u32;
```

The greatest `u32`.

### `u32.parse`

```ts
function parse(s: string, radix?: i32): u32;
```

Strict integer parsing: optional sign, one or more digits of the radix, which is 10 when it is left out, and no
whitespace. Throws `SyntaxError` `ERR_NUM_PARSE`, `RangeError` `ERR_INT_RANGE`, and `RangeError` `ERR_RADIX` for a radix
outside 2 to 36.

### `u32.tryParse`

```ts
function tryParse(s: string, radix?: i32): Result<u32, NumError>;
```

What `parse` gives, or the error it throws as the error of the `Result` (D-011). A wrong radix throws.

### `u64.wrapping`

```ts
function wrapping(value: IntSource): u64;
```

The low bits of `value` without its fraction, in two's complement; 0 for `NaN` and the infinities.

### `u64.saturating`

```ts
function saturating(value: IntSource): u64;
```

`value` without its fraction, or the limit of the type nearest to it; 0 for `NaN`.

### `u64.MIN`

```ts
const MIN: u64;
```

The least `u64`.

### `u64.MAX`

```ts
const MAX: u64;
```

The greatest `u64`.

### `u64.parse`

```ts
function parse(s: string, radix?: i32): u64;
```

Strict integer parsing: optional sign, one or more digits of the radix, which is 10 when it is left out, and no
whitespace. Throws `SyntaxError` `ERR_NUM_PARSE`, `RangeError` `ERR_INT_RANGE`, and `RangeError` `ERR_RADIX` for a radix
outside 2 to 36.

### `u64.tryParse`

```ts
function tryParse(s: string, radix?: i32): Result<u64, NumError>;
```

What `parse` gives, or the error it throws as the error of the `Result` (D-011). A wrong radix throws.

### `idiv`

```ts
function idiv<T extends IntType>(a: T, b: T): T;
```

Integer division truncating toward zero; `ERR_DIV_ZERO`; overflow (`MIN / -1`) per 004 FR-006.

### `irem`

```ts
function irem<T extends IntType>(a: T, b: T): T;
```

Remainder with the sign of the dividend.

### `imod`

```ts
function imod<T extends IntType>(a: T, b: T): T;
```

Euclidean modulo, result in `[0, |b|)`.

### `checkedAdd`

```ts
function checkedAdd<T extends IntType>(a: T, b: T): T | null;
```

`null` on overflow in every build.

### `checkedSub`

```ts
function checkedSub<T extends IntType>(a: T, b: T): T | null;
```

The difference, or `null` on overflow in every build.

### `checkedMul`

```ts
function checkedMul<T extends IntType>(a: T, b: T): T | null;
```

The product, or `null` on overflow in every build.

### `wrappingAdd`

```ts
function wrappingAdd<T extends IntType>(a: T, b: T): T;
```

Modular in every build.

### `wrappingSub`

```ts
function wrappingSub<T extends IntType>(a: T, b: T): T;
```

The low bits of the difference in every build.

### `wrappingMul`

```ts
function wrappingMul<T extends IntType>(a: T, b: T): T;
```

The low bits of the product in every build.

### `saturatingAdd`

```ts
function saturatingAdd<T extends IntType>(a: T, b: T): T;
```

The sum, or the limit of the type nearest to it.

### `saturatingSub`

```ts
function saturatingSub<T extends IntType>(a: T, b: T): T;
```

The difference, or the limit of the type nearest to it.

### `saturatingMul`

```ts
function saturatingMul<T extends IntType>(a: T, b: T): T;
```

The product, or the limit of the type nearest to it.

### `popcount`

```ts
function popcount<T extends IntType>(a: T): i32;
```

How many bits of `a` are 1, in two's complement.

### `leadingZeros`

```ts
function leadingZeros<T extends IntType>(a: T): i32;
```

How many bits are 0 above the highest 1; the width of the type for 0.

### `trailingZeros`

```ts
function trailingZeros<T extends IntType>(a: T): i32;
```

How many bits are 0 below the lowest 1; the width of the type for 0.

### `rotateLeft`

```ts
function rotateLeft<T extends IntType>(a: T, n: i32): T;
```

The bits of `a` moved `n` places up, those that fall off at the top brought in at the bottom. `n` counts modulo the
width of the type, so a negative one rotates to the right.

### `rotateRight`

```ts
function rotateRight<T extends IntType>(a: T, n: i32): T;
```

The bits of `a` moved `n` places down, those that fall off at the bottom brought in at the top, with `n` as in
`rotateLeft`.

### `byteSwap`

```ts
function byteSwap<T extends IntType>(a: T): T;
```

The bytes of `a` in the opposite order; a `u8` is its own.

### `isPowerOfTwo`

```ts
function isPowerOfTwo<T extends IntType>(a: T): boolean;
```

Whether `a` is 1, 2, 4 and so on; `false` for 0 and for a negative one.

### `abs`

```ts
function abs<T extends IntType>(a: T): T;
```

Overflow on `MIN` per 004 FR-006.

### `clamp`

```ts
function clamp<T extends NumType>(v: T, lo: T, hi: T): T;
```

`lo` when `v` is below it, `hi` when `v` is above it, and `v` otherwise, a `NaN` too. When `lo` is above `hi` the result
is `hi`.

### `bigintModPow`

```ts
function bigintModPow(base: bigint, exp: bigint, mod: bigint): bigint;
```

`base` to the power `exp`, modulo the magnitude of `mod`: from 0 up to it. Its time depends on the values, so it is not
for secret keys. `RangeError` `ERR_DIV_ZERO` when `mod` is 0 and `ERR_BIGINT_RANGE` when `exp` is negative.

### `bigintGcd`

```ts
function bigintGcd(a: bigint, b: bigint): bigint;
```

The greatest common divisor, never negative; 0 when both are 0.

### `bigintSqrt`

```ts
function bigintSqrt(a: bigint): bigint;
```

The greatest integer whose square is not above `a`; `RangeError` `ERR_BIGINT_RANGE` for a negative one.

### `bigintBitLength`

```ts
function bigintBitLength(a: bigint): i64;
```

How many bits the magnitude of `a` has; 0 for 0.

### `bigintToBytes`

```ts
function bigintToBytes(a: bigint, order?: "be" | "le"): Uint8Array;
```

The two's complement of `a` in as few bytes as hold it with its sign: 127 is one byte and 128 is two. `order` is `"be"`
when it is left out.

### `bigintFromBytes`

```ts
function bigintFromBytes(b: Uint8Array, order?: "be" | "le", signed?: boolean): bigint;
```

The integer of the bytes, in two's complement unless `signed` is `false`. `order` is `"be"` when it is left out. No
bytes are 0.

### `decimal`

```ts
class decimal { private constructor(); }
```

128-bit decimal of 010 FR-013: 28 significant digits, scale 0 to 28. Never `f64` for money (section 3.2).

### `decimal.from`

```ts
static from(value: string | i64 | i32 | bigint, scale?: i32): decimal;
```

The exact value, with the scale it is written with, or with `scale` digits after the point: `decimal.from(5, 2)` is
`5.00`. A string has a sign or not, digits with a point or without it, and an exponent or none; any other throws
`SyntaxError` `ERR_NUM_PARSE`. A value that needs more than 28 digits, or more than `scale` after the point, throws
`RangeError` `ERR_DECIMAL_RANGE`.

### `decimal.fromNumber`

```ts
static fromNumber(value: f64, scale: i32, mode?: RoundingMode): decimal;
```

The exact value of the float rounded to `scale` digits: `fromNumber(2.675, 2)` is `2.67`, since the float is below
2.675. `ERR_NOT_FINITE` for `NaN` and the infinities, `ERR_DECIMAL_RANGE` when it does not fit.

### `decimal.parse`

```ts
static parse(s: string): decimal;
```

The value of a text, with the scale that it is written with: `1.50` has 2. The notation is that of `decimal.from`.
Throws `SyntaxError` `ERR_NUM_PARSE` or `RangeError` `ERR_DECIMAL_RANGE`.

### `decimal.tryParse`

```ts
static tryParse(s: string): Result<decimal, NumError>;
```

What `decimal.parse` gives, or the error it throws as the error of the `Result` (D-011).

### `decimal.ZERO`

```ts
static readonly ZERO: decimal;
```

The value 0, with scale 0.

### `decimal.ONE`

```ts
static readonly ONE: decimal;
```

The value 1, with scale 0.

### `decimal.prototype.add`

```ts
add(other: decimal): decimal;
```

Exact, with the greater of both scales, less the zeros at the end that do not fit. A sum of more than 28 digits throws
`RangeError` `ERR_DECIMAL_RANGE`.

### `decimal.prototype.sub`

```ts
sub(other: decimal): decimal;
```

Exact, as `add`.

### `decimal.prototype.mul`

```ts
mul(other: decimal): decimal;
```

Exact: the scale is the sum of both, less the zeros at the end that do not fit; `ERR_DECIMAL_RANGE` when the product
needs more than 28 digits.

### `decimal.prototype.div`

```ts
div(other: decimal, scale?: i32, mode?: RoundingMode): decimal;
```

The quotient rounded to `scale` digits after the point; `ERR_DECIMAL_RANGE` when it does not fit in 28 digits with them.
Without `scale` it keeps as many as fit, up to 28 after the point, and no zeros at the end. `RangeError` `ERR_DIV_ZERO`.

### `decimal.prototype.rem`

```ts
rem(other: decimal): decimal;
```

What the division rounded towards zero leaves, with the sign of `this`. Exact; `ERR_DIV_ZERO`.

### `decimal.prototype.neg`

```ts
neg(): decimal;
```

The value with the opposite sign; 0 has none.

### `decimal.prototype.abs`

```ts
abs(): decimal;
```

The value without its sign.

### `decimal.prototype.round`

```ts
round(scale: i32, mode?: RoundingMode): decimal;
```

The value with `scale` digits after the point; itself when it has no more. `mode` is `"half-even"` when it is left out.
`half-` modes round to the nearest and break a tie as they say, `up` goes away from zero, `down` towards it, `ceil` up
and `floor` down. `scale` is 0 to 28 (`ERR_DECIMAL_RANGE`).

### `decimal.prototype.compare`

```ts
compare(other: decimal): -1 | 0 | 1;
```

-1, 0 or 1 when `this` is less than `other`, equal or greater, by their values.

### `decimal.prototype.equals`

```ts
equals(other: decimal): boolean;
```

Numeric equality: `1.0` equals `1.00`.

### `decimal.prototype.lt`

```ts
lt(other: decimal): boolean;
```

Whether `this` is less than `other`.

### `decimal.prototype.lte`

```ts
lte(other: decimal): boolean;
```

Whether `this` is not greater than `other`.

### `decimal.prototype.gt`

```ts
gt(other: decimal): boolean;
```

Whether `this` is greater than `other`.

### `decimal.prototype.gte`

```ts
gte(other: decimal): boolean;
```

Whether `this` is not less than `other`.

### `decimal.prototype.isZero`

```ts
isZero(): boolean;
```

Whether the value is 0, with any scale.

### `decimal.prototype.sign`

```ts
sign(): -1 | 0 | 1;
```

-1, 0 or 1 for a value below 0, 0 or one above it.

### `decimal.prototype.scale`

```ts
readonly scale: i32;
```

How many digits are after the point, the zeros at the end included.

### `decimal.prototype.toFixed`

```ts
toFixed(scale: i32, mode?: RoundingMode): string;
```

The text of the value rounded to `scale` digits after the point, with zeros up to that many. `scale` is 0 to 28
(`ERR_DECIMAL_RANGE`), and `mode` is `"half-even"` when it is left out.

### `decimal.prototype.toString`

```ts
toString(): string;
```

Plain notation, no exponent.

### `decimal.prototype.toJSON`

```ts
toJSON(): string;
```

Serialized as a string so no precision is lost.

### `decimal.prototype.toNumber`

```ts
toNumber(): f64;
```

The number nearest to the value.

### `decimal.prototype.toI64`

```ts
toI64(mode?: RoundingMode): i64;
```

The value rounded to an integer; `RangeError` `ERR_INT_RANGE` when an `i64` does not hold it. `mode` is `"half-even"`
when it is left out.

### `decimal.prototype.format`

```ts
format(locale: string, options?: Intl.NumberFormatOptions): string;
```

CLDR formatting with the exact digits.
