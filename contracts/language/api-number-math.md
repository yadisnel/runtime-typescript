# Contract: `Number`, `Math`, `Boolean` and `BigInt`

Numeric semantics.

### `Number`

```ts
function Number(value: unknown): number;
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
static parseFloat(s: string): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Number.parseInt`

```ts
static parseInt(s: string, radix?: number): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Number.EPSILON`

```ts
static readonly EPSILON: number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Number.MAX_SAFE_INTEGER`

```ts
static readonly MAX_SAFE_INTEGER: number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Number.MIN_SAFE_INTEGER`

```ts
static readonly MIN_SAFE_INTEGER: number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Number.MAX_VALUE`

```ts
static readonly MAX_VALUE: number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Number.MIN_VALUE`

```ts
static readonly MIN_VALUE: number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Number.NaN`

```ts
static readonly NaN: number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Number.POSITIVE_INFINITY`

```ts
static readonly POSITIVE_INFINITY: number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Number.NEGATIVE_INFINITY`

```ts
static readonly NEGATIVE_INFINITY: number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Number.prototype.toString`

```ts
toString(radix?: number): string;
```

The digits of the number in that base, from 2 to 36.

### `Number.prototype.toFixed`

```ts
toFixed(digits?: number): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Number.prototype.toExponential`

```ts
toExponential(digits?: number): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Number.prototype.toPrecision`

```ts
toPrecision(digits?: number): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Number.prototype.toLocaleString`

```ts
toLocaleString(locales?: string | string[], options?: Intl.NumberFormatOptions): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Number.prototype.valueOf`

```ts
valueOf(): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.abs`

```ts
abs(x: number): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.acos`

```ts
acos(x: number): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.acosh`

```ts
acosh(x: number): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.asin`

```ts
asin(x: number): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.asinh`

```ts
asinh(x: number): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.atan`

```ts
atan(x: number): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.atanh`

```ts
atanh(x: number): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.cbrt`

```ts
cbrt(x: number): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.ceil`

```ts
ceil(x: number): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.clz32`

```ts
clz32(x: number): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.cos`

```ts
cos(x: number): number;
```

Correctly rounded where ECMAScript requires it; otherwise the results of the reference engine within 1 ulp.

### `Math.cosh`

```ts
cosh(x: number): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.exp`

```ts
exp(x: number): number;
```

Correctly rounded where ECMAScript requires it; otherwise the results of the reference engine within 1 ulp.

### `Math.expm1`

```ts
expm1(x: number): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.floor`

```ts
floor(x: number): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.fround`

```ts
fround(x: number): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.f16round`

```ts
f16round(x: number): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.log`

```ts
log(x: number): number;
```

Correctly rounded where ECMAScript requires it; otherwise the results of the reference engine within 1 ulp.

### `Math.log10`

```ts
log10(x: number): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.log1p`

```ts
log1p(x: number): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.log2`

```ts
log2(x: number): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.round`

```ts
round(x: number): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.sign`

```ts
sign(x: number): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.sin`

```ts
sin(x: number): number;
```

Correctly rounded where ECMAScript requires it; otherwise the results of the reference engine within 1 ulp.

### `Math.sinh`

```ts
sinh(x: number): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.sqrt`

```ts
sqrt(x: number): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.tan`

```ts
tan(x: number): number;
```

Correctly rounded where ECMAScript requires it; otherwise the results of the reference engine within 1 ulp.

### `Math.tanh`

```ts
tanh(x: number): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.trunc`

```ts
trunc(x: number): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.atan2`

```ts
atan2(y: number, x: number): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.hypot`

```ts
hypot(...values: number[]): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.imul`

```ts
imul(a: number, b: number): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.max`

```ts
max(...values: number[]): number;
```

Integer types keep their type when every argument has it.

### `Math.min`

```ts
min(...values: number[]): number;
```

Integer types keep their type when every argument has it.

### `Math.pow`

```ts
pow(x: number, y: number): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.random`

```ts
random(): number;
```

xoshiro256** per core, seeded from the OS; deterministic under `rt test --seed` (JD-013).

### `Math.E`

```ts
readonly E: number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.LN10`

```ts
readonly LN10: number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.LN2`

```ts
readonly LN2: number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.LOG10E`

```ts
readonly LOG10E: number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.LOG2E`

```ts
readonly LOG2E: number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.PI`

```ts
readonly PI: number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.SQRT1_2`

```ts
readonly SQRT1_2: number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Math.SQRT2`

```ts
readonly SQRT2: number;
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
function BigInt(value: string | number | bigint | boolean): bigint;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.
A number with decimals, a `NaN` or an infinity throws `RangeError` `ERR_NOT_INTEGER`; a text that is no integer,
`SyntaxError` `ERR_BIGINT_SYNTAX`.

### `BigInt.asIntN`

```ts
static asIntN(bits: number, value: bigint): bigint;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.
`bits` below 0 or over 2^53 − 1 throws `RangeError` `ERR_BIGINT_RANGE`.

### `BigInt.asUintN`

```ts
static asUintN(bits: number, value: bigint): bigint;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.
`bits` below 0 or over 2^53 − 1 throws `RangeError` `ERR_BIGINT_RANGE`.

### `BigInt.prototype.toString`

```ts
toString(radix?: number): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `BigInt.prototype.toLocaleString`

```ts
toLocaleString(locales?: string | string[]): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.
