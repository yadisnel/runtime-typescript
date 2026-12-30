# Contract: `Number`, `Math`, `Boolean` and `BigInt`

Numeric semantics.

### `Number`

```ts
function Number(value: unknown): f64;
```

ECMAScript `ToNumber` for primitives.

### `Number.isFinite`

```ts
static isFinite(value: unknown): boolean;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Number.isInteger`

```ts
static isInteger(value: unknown): boolean;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Number.isNaN`

```ts
static isNaN(value: unknown): boolean;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Number.isSafeInteger`

```ts
static isSafeInteger(value: unknown): boolean;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Number.parseFloat`

```ts
static parseFloat(s: string): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Number.parseInt`

```ts
static parseInt(s: string, radix?: i32): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Number.EPSILON`

```ts
static readonly EPSILON: f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Number.MAX_SAFE_INTEGER`

```ts
static readonly MAX_SAFE_INTEGER: f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Number.MIN_SAFE_INTEGER`

```ts
static readonly MIN_SAFE_INTEGER: f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Number.MAX_VALUE`

```ts
static readonly MAX_VALUE: f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Number.MIN_VALUE`

```ts
static readonly MIN_VALUE: f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Number.NaN`

```ts
static readonly NaN: f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Number.POSITIVE_INFINITY`

```ts
static readonly POSITIVE_INFINITY: f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Number.NEGATIVE_INFINITY`

```ts
static readonly NEGATIVE_INFINITY: f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Number.prototype.toString`

```ts
toString(radix?: i32): string;
```

The digits of the number in that base, from 2 to 36.

### `Number.prototype.toFixed`

```ts
toFixed(digits?: i32): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Number.prototype.toExponential`

```ts
toExponential(digits?: i32): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Number.prototype.toPrecision`

```ts
toPrecision(digits?: i32): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Number.prototype.toLocaleString`

```ts
toLocaleString(locales?: string | string[], options?: Intl.NumberFormatOptions): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Number.prototype.valueOf`

```ts
valueOf(): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.abs`

```ts
abs(x: f64): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.acos`

```ts
acos(x: f64): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.acosh`

```ts
acosh(x: f64): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.asin`

```ts
asin(x: f64): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.asinh`

```ts
asinh(x: f64): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.atan`

```ts
atan(x: f64): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.atanh`

```ts
atanh(x: f64): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.cbrt`

```ts
cbrt(x: f64): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.ceil`

```ts
ceil(x: f64): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.clz32`

```ts
clz32(x: f64): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.cos`

```ts
cos(x: f64): f64;
```

Correctly rounded where ECMAScript requires it; otherwise the results of the reference engine within 1 ulp.

### `Math.cosh`

```ts
cosh(x: f64): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.exp`

```ts
exp(x: f64): f64;
```

Correctly rounded where ECMAScript requires it; otherwise the results of the reference engine within 1 ulp.

### `Math.expm1`

```ts
expm1(x: f64): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.floor`

```ts
floor(x: f64): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.fround`

```ts
fround(x: f64): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.f16round`

```ts
f16round(x: f64): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.log`

```ts
log(x: f64): f64;
```

Correctly rounded where ECMAScript requires it; otherwise the results of the reference engine within 1 ulp.

### `Math.log10`

```ts
log10(x: f64): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.log1p`

```ts
log1p(x: f64): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.log2`

```ts
log2(x: f64): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.round`

```ts
round(x: f64): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.sign`

```ts
sign(x: f64): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.sin`

```ts
sin(x: f64): f64;
```

Correctly rounded where ECMAScript requires it; otherwise the results of the reference engine within 1 ulp.

### `Math.sinh`

```ts
sinh(x: f64): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.sqrt`

```ts
sqrt(x: f64): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.tan`

```ts
tan(x: f64): f64;
```

Correctly rounded where ECMAScript requires it; otherwise the results of the reference engine within 1 ulp.

### `Math.tanh`

```ts
tanh(x: f64): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.trunc`

```ts
trunc(x: f64): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.atan2`

```ts
atan2(y: f64, x: f64): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.hypot`

```ts
hypot(...values: f64[]): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.imul`

```ts
imul(a: f64, b: f64): i32;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.max`

```ts
max(...values: f64[]): f64;
```

Integer types keep their type when every argument has it.

### `Math.min`

```ts
min(...values: f64[]): f64;
```

Integer types keep their type when every argument has it.

### `Math.pow`

```ts
pow(x: f64, y: f64): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.random`

```ts
random(): f64;
```

xoshiro256** per core, seeded from the OS; deterministic under `rt test --seed` (JD-013).

### `Math.E`

```ts
readonly E: f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.LN10`

```ts
readonly LN10: f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.LN2`

```ts
readonly LN2: f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.LOG10E`

```ts
readonly LOG10E: f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.LOG2E`

```ts
readonly LOG2E: f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.PI`

```ts
readonly PI: f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.SQRT1_2`

```ts
readonly SQRT1_2: f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.SQRT2`

```ts
readonly SQRT2: f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Boolean`

```ts
function Boolean(value: unknown): boolean;
```

ECMAScript `ToBoolean`.

### `Boolean.prototype.toString`

```ts
toString(): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Boolean.prototype.valueOf`

```ts
valueOf(): boolean;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `BigInt`

```ts
function BigInt(value: string | f64 | bigint | boolean): bigint;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.
A number with decimals, a `NaN` or an infinity throws `RangeError` `ERR_NOT_INTEGER`; a text that is no integer,
`SyntaxError` `ERR_BIGINT_SYNTAX`.

### `BigInt.asIntN`

```ts
static asIntN(bits: i32, value: bigint): bigint;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.
`bits` below 0 or over 2^53 − 1 throws `RangeError` `ERR_BIGINT_RANGE`.

### `BigInt.asUintN`

```ts
static asUintN(bits: i32, value: bigint): bigint;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.
`bits` below 0 or over 2^53 − 1 throws `RangeError` `ERR_BIGINT_RANGE`.

### `BigInt.prototype.toString`

```ts
toString(radix?: i32): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `BigInt.prototype.toLocaleString`

```ts
toLocaleString(locales?: string | string[]): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.
