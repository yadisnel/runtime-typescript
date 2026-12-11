# Contract: `rt:num`

Exports of `rt:num`. `IntType` is `i32 | i64 | u8 | u32 | u64`; `NumType` adds `f32` and `f64`; `RoundingMode` is the union of the seven modes; `NumError` has `code` and `message`.

### `i32`

```ts
function i32(value: number | bigint | string): i32;
```

Converts explicitly: floats are truncated toward zero; a value out of range throws `RangeError` `ERR_INT_RANGE`; `NaN` and infinities throw `ERR_NOT_FINITE`; strings are parsed as decimal integers or floats.

### `i64`

```ts
function i64(value: number | bigint | string): i64;
```

Converts explicitly: floats are truncated toward zero; a value out of range throws `RangeError` `ERR_INT_RANGE`; `NaN` and infinities throw `ERR_NOT_FINITE`; strings are parsed as decimal integers or floats.

### `u8`

```ts
function u8(value: number | bigint | string): u8;
```

Converts explicitly: floats are truncated toward zero; a value out of range throws `RangeError` `ERR_INT_RANGE`; `NaN` and infinities throw `ERR_NOT_FINITE`; strings are parsed as decimal integers or floats.

### `u32`

```ts
function u32(value: number | bigint | string): u32;
```

Converts explicitly: floats are truncated toward zero; a value out of range throws `RangeError` `ERR_INT_RANGE`; `NaN` and infinities throw `ERR_NOT_FINITE`; strings are parsed as decimal integers or floats.

### `u64`

```ts
function u64(value: number | bigint | string): u64;
```

Converts explicitly: floats are truncated toward zero; a value out of range throws `RangeError` `ERR_INT_RANGE`; `NaN` and infinities throw `ERR_NOT_FINITE`; strings are parsed as decimal integers or floats.

### `f32`

```ts
function f32(value: number | bigint | string): f32;
```

Widens or rounds to nearest; strings are parsed with ECMAScript rules.

### `f64`

```ts
function f64(value: number | bigint | string): f64;
```

Widens or rounds to nearest; strings are parsed with ECMAScript rules.

### `i32.wrapping`

```ts
function wrapping(value: number | bigint): i32;
```

Converts with modular wrapping instead of throwing.

### `i32.saturating`

```ts
function saturating(value: number | bigint): i32;
```

Converts clamping to the range.

### `i32.MIN`

```ts
const MIN: i32;
```

Behaviour as described; errors carry the stable codes of this specification.

### `i32.MAX`

```ts
const MAX: i32;
```

Behaviour as described; errors carry the stable codes of this specification.

### `i32.parse`

```ts
function parse(s: string, radix?: i32): i32;
```

Strict integer parsing: optional sign, digits of the radix, no whitespace; `SyntaxError` `ERR_NUM_PARSE` or `RangeError` `ERR_INT_RANGE`.

### `i32.tryParse`

```ts
function tryParse(s: string, radix?: i32): Result<i32, NumError>;
```

D-011 variant.

### `i64.wrapping`

```ts
function wrapping(value: number | bigint): i64;
```

Converts with modular wrapping instead of throwing.

### `i64.saturating`

```ts
function saturating(value: number | bigint): i64;
```

Converts clamping to the range.

### `i64.MIN`

```ts
const MIN: i64;
```

Behaviour as described; errors carry the stable codes of this specification.

### `i64.MAX`

```ts
const MAX: i64;
```

Behaviour as described; errors carry the stable codes of this specification.

### `i64.parse`

```ts
function parse(s: string, radix?: i32): i64;
```

Strict integer parsing: optional sign, digits of the radix, no whitespace; `SyntaxError` `ERR_NUM_PARSE` or `RangeError` `ERR_INT_RANGE`.

### `i64.tryParse`

```ts
function tryParse(s: string, radix?: i32): Result<i64, NumError>;
```

D-011 variant.

### `u8.wrapping`

```ts
function wrapping(value: number | bigint): u8;
```

Converts with modular wrapping instead of throwing.

### `u8.saturating`

```ts
function saturating(value: number | bigint): u8;
```

Converts clamping to the range.

### `u8.MIN`

```ts
const MIN: u8;
```

Behaviour as described; errors carry the stable codes of this specification.

### `u8.MAX`

```ts
const MAX: u8;
```

Behaviour as described; errors carry the stable codes of this specification.

### `u8.parse`

```ts
function parse(s: string, radix?: i32): u8;
```

Strict integer parsing: optional sign, digits of the radix, no whitespace; `SyntaxError` `ERR_NUM_PARSE` or `RangeError` `ERR_INT_RANGE`.

### `u8.tryParse`

```ts
function tryParse(s: string, radix?: i32): Result<u8, NumError>;
```

D-011 variant.

### `u32.wrapping`

```ts
function wrapping(value: number | bigint): u32;
```

Converts with modular wrapping instead of throwing.

### `u32.saturating`

```ts
function saturating(value: number | bigint): u32;
```

Converts clamping to the range.

### `u32.MIN`

```ts
const MIN: u32;
```

Behaviour as described; errors carry the stable codes of this specification.

### `u32.MAX`

```ts
const MAX: u32;
```

Behaviour as described; errors carry the stable codes of this specification.

### `u32.parse`

```ts
function parse(s: string, radix?: i32): u32;
```

Strict integer parsing: optional sign, digits of the radix, no whitespace; `SyntaxError` `ERR_NUM_PARSE` or `RangeError` `ERR_INT_RANGE`.

### `u32.tryParse`

```ts
function tryParse(s: string, radix?: i32): Result<u32, NumError>;
```

D-011 variant.

### `u64.wrapping`

```ts
function wrapping(value: number | bigint): u64;
```

Converts with modular wrapping instead of throwing.

### `u64.saturating`

```ts
function saturating(value: number | bigint): u64;
```

Converts clamping to the range.

### `u64.MIN`

```ts
const MIN: u64;
```

Behaviour as described; errors carry the stable codes of this specification.

### `u64.MAX`

```ts
const MAX: u64;
```

Behaviour as described; errors carry the stable codes of this specification.

### `u64.parse`

```ts
function parse(s: string, radix?: i32): u64;
```

Strict integer parsing: optional sign, digits of the radix, no whitespace; `SyntaxError` `ERR_NUM_PARSE` or `RangeError` `ERR_INT_RANGE`.

### `u64.tryParse`

```ts
function tryParse(s: string, radix?: i32): Result<u64, NumError>;
```

D-011 variant.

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

Behaviour as described; errors carry the stable codes of this specification.

### `checkedMul`

```ts
function checkedMul<T extends IntType>(a: T, b: T): T | null;
```

Behaviour as described; errors carry the stable codes of this specification.

### `wrappingAdd`

```ts
function wrappingAdd<T extends IntType>(a: T, b: T): T;
```

Modular in every build.

### `wrappingSub`

```ts
function wrappingSub<T extends IntType>(a: T, b: T): T;
```

Behaviour as described; errors carry the stable codes of this specification.

### `wrappingMul`

```ts
function wrappingMul<T extends IntType>(a: T, b: T): T;
```

Behaviour as described; errors carry the stable codes of this specification.

### `saturatingAdd`

```ts
function saturatingAdd<T extends IntType>(a: T, b: T): T;
```

Behaviour as described; errors carry the stable codes of this specification.

### `saturatingSub`

```ts
function saturatingSub<T extends IntType>(a: T, b: T): T;
```

Behaviour as described; errors carry the stable codes of this specification.

### `saturatingMul`

```ts
function saturatingMul<T extends IntType>(a: T, b: T): T;
```

Behaviour as described; errors carry the stable codes of this specification.

### `popcount`

```ts
function popcount<T extends IntType>(a: T): i32;
```

Behaviour as described; errors carry the stable codes of this specification.

### `leadingZeros`

```ts
function leadingZeros<T extends IntType>(a: T): i32;
```

Behaviour as described; errors carry the stable codes of this specification.

### `trailingZeros`

```ts
function trailingZeros<T extends IntType>(a: T): i32;
```

Behaviour as described; errors carry the stable codes of this specification.

### `rotateLeft`

```ts
function rotateLeft<T extends IntType>(a: T, n: i32): T;
```

Behaviour as described; errors carry the stable codes of this specification.

### `rotateRight`

```ts
function rotateRight<T extends IntType>(a: T, n: i32): T;
```

Behaviour as described; errors carry the stable codes of this specification.

### `byteSwap`

```ts
function byteSwap<T extends IntType>(a: T): T;
```

Behaviour as described; errors carry the stable codes of this specification.

### `isPowerOfTwo`

```ts
function isPowerOfTwo<T extends IntType>(a: T): boolean;
```

Behaviour as described; errors carry the stable codes of this specification.

### `abs`

```ts
function abs<T extends IntType>(a: T): T;
```

Overflow on `MIN` per 004 FR-006.

### `clamp`

```ts
function clamp<T extends NumType>(v: T, lo: T, hi: T): T;
```

Behaviour as described; errors carry the stable codes of this specification.

### `bigintModPow`

```ts
function bigintModPow(base: bigint, exp: bigint, mod: bigint): bigint;
```

Constant-time-independent fast modular exponentiation.

### `bigintGcd`

```ts
function bigintGcd(a: bigint, b: bigint): bigint;
```

Behaviour as described; errors carry the stable codes of this specification.

### `bigintSqrt`

```ts
function bigintSqrt(a: bigint): bigint;
```

Integer square root; `RangeError` for negatives.

### `bigintBitLength`

```ts
function bigintBitLength(a: bigint): i64;
```

Behaviour as described; errors carry the stable codes of this specification.

### `bigintToBytes`

```ts
function bigintToBytes(a: bigint, order?: "be" | "le"): Uint8Array;
```

Two's complement minimal length.

### `bigintFromBytes`

```ts
function bigintFromBytes(b: Uint8Array, order?: "be" | "le", signed?: boolean): bigint;
```

Behaviour as described; errors carry the stable codes of this specification.

### `decimal`

```ts
class decimal { private constructor(); }
```

128-bit decimal of 010 FR-013: 28 significant digits, scale 0 to 28. Never `f64` for money (section 3.2).

### `decimal.from`

```ts
static from(value: string | i64 | i32 | bigint, scale?: i32): decimal;
```

Exact; strings in plain or exponent notation; `RangeError` `ERR_DECIMAL_RANGE` beyond 28 digits.

### `decimal.fromNumber`

```ts
static fromNumber(value: f64, scale: i32, mode?: RoundingMode): decimal;
```

Explicit lossy conversion from a float, rounded to `scale`.

### `decimal.parse`

```ts
static parse(s: string): decimal;
```

Behaviour as described; errors carry the stable codes of this specification.

### `decimal.tryParse`

```ts
static tryParse(s: string): Result<decimal, NumError>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `decimal.ZERO`

```ts
static readonly ZERO: decimal;
```

Behaviour as described; errors carry the stable codes of this specification.

### `decimal.ONE`

```ts
static readonly ONE: decimal;
```

Behaviour as described; errors carry the stable codes of this specification.

### `decimal.prototype.add`

```ts
add(other: decimal): decimal;
```

Exact; overflow throws `ERR_DECIMAL_RANGE`.

### `decimal.prototype.sub`

```ts
sub(other: decimal): decimal;
```

Behaviour as described; errors carry the stable codes of this specification.

### `decimal.prototype.mul`

```ts
mul(other: decimal): decimal;
```

Behaviour as described; errors carry the stable codes of this specification.

### `decimal.prototype.div`

```ts
div(other: decimal, scale?: i32, mode?: RoundingMode): decimal;
```

Default scale 28 trimmed of trailing zeros; `ERR_DIV_ZERO`.

### `decimal.prototype.rem`

```ts
rem(other: decimal): decimal;
```

Behaviour as described; errors carry the stable codes of this specification.

### `decimal.prototype.neg`

```ts
neg(): decimal;
```

Behaviour as described; errors carry the stable codes of this specification.

### `decimal.prototype.abs`

```ts
abs(): decimal;
```

Behaviour as described; errors carry the stable codes of this specification.

### `decimal.prototype.round`

```ts
round(scale: i32, mode?: RoundingMode): decimal;
```

Modes `half-even` (default), `half-up`, `half-down`, `up`, `down`, `ceil`, `floor`.

### `decimal.prototype.compare`

```ts
compare(other: decimal): -1 | 0 | 1;
```

Behaviour as described; errors carry the stable codes of this specification.

### `decimal.prototype.equals`

```ts
equals(other: decimal): boolean;
```

Numeric equality: `1.0` equals `1.00`.

### `decimal.prototype.lt`

```ts
lt(other: decimal): boolean;
```

Behaviour as described; errors carry the stable codes of this specification.

### `decimal.prototype.lte`

```ts
lte(other: decimal): boolean;
```

Behaviour as described; errors carry the stable codes of this specification.

### `decimal.prototype.gt`

```ts
gt(other: decimal): boolean;
```

Behaviour as described; errors carry the stable codes of this specification.

### `decimal.prototype.gte`

```ts
gte(other: decimal): boolean;
```

Behaviour as described; errors carry the stable codes of this specification.

### `decimal.prototype.isZero`

```ts
isZero(): boolean;
```

Behaviour as described; errors carry the stable codes of this specification.

### `decimal.prototype.sign`

```ts
sign(): -1 | 0 | 1;
```

Behaviour as described; errors carry the stable codes of this specification.

### `decimal.prototype.scale`

```ts
readonly scale: i32;
```

Behaviour as described; errors carry the stable codes of this specification.

### `decimal.prototype.toFixed`

```ts
toFixed(scale: i32, mode?: RoundingMode): string;
```

Behaviour as described; errors carry the stable codes of this specification.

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

Explicit lossy conversion.

### `decimal.prototype.toI64`

```ts
toI64(mode?: RoundingMode): i64;
```

Behaviour as described; errors carry the stable codes of this specification.

### `decimal.prototype.format`

```ts
format(locale: string, options?: Intl.NumberFormatOptions): string;
```

CLDR formatting with the exact digits.
