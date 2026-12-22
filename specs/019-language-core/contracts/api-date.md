# Contract: `Date`

ECMAScript `Date`; `rt:time` (028) is the richer API.

### `Date`

```ts
constructor(value?: f64 | string | Date); constructor(year: i32, month: i32, day?: i32, hours?: i32, minutes?: i32, seconds?: i32, ms?: i32);
```

Time zone from `TZ` read once at startup, UTC by default (JD-012) and for a name that the IANA database does not have;
zone data embedded from IANA (028). A local time that the clocks jump over is read with the offset before the change, and
one that they show twice is the first. A field that is `undefined` makes the date invalid, and one that is missing has the
value of the standard.

### `Date.now`

```ts
static now(): f64;
```

The core's cached clock, refreshed every reactor iteration, with millisecond resolution: it stays the same while
synchronous code runs.

### `Date.parse`

```ts
static parse(s: string): f64;
```

The date-time format of ECMAScript, a subset of ISO 8601, with any number of digits in the fraction of a second, and the
formats of `toString` and `toUTCString`; other texts return `NaN` (JD-033).

### `Date.UTC`

```ts
static UTC(year: i32, month?: i32, day?: i32, hours?: i32, minutes?: i32, seconds?: i32, ms?: i32): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.getDate`

```ts
getDate(): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.getUTCDate`

```ts
getUTCDate(): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.getDay`

```ts
getDay(): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.getUTCDay`

```ts
getUTCDay(): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.getFullYear`

```ts
getFullYear(): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.getUTCFullYear`

```ts
getUTCFullYear(): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.getHours`

```ts
getHours(): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.getUTCHours`

```ts
getUTCHours(): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.getMilliseconds`

```ts
getMilliseconds(): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.getUTCMilliseconds`

```ts
getUTCMilliseconds(): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.getMinutes`

```ts
getMinutes(): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.getUTCMinutes`

```ts
getUTCMinutes(): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.getMonth`

```ts
getMonth(): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.getUTCMonth`

```ts
getUTCMonth(): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.getSeconds`

```ts
getSeconds(): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.getUTCSeconds`

```ts
getUTCSeconds(): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.getTime`

```ts
getTime(): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.getTimezoneOffset`

```ts
getTimezoneOffset(): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests (JD-035).

### `Date.prototype.setDate`

```ts
setDate(...values: f64[]): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.setUTCDate`

```ts
setUTCDate(...values: f64[]): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.setFullYear`

```ts
setFullYear(...values: f64[]): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.setUTCFullYear`

```ts
setUTCFullYear(...values: f64[]): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.setHours`

```ts
setHours(...values: f64[]): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.setUTCHours`

```ts
setUTCHours(...values: f64[]): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.setMilliseconds`

```ts
setMilliseconds(...values: f64[]): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.setUTCMilliseconds`

```ts
setUTCMilliseconds(...values: f64[]): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.setMinutes`

```ts
setMinutes(...values: f64[]): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.setUTCMinutes`

```ts
setUTCMinutes(...values: f64[]): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.setMonth`

```ts
setMonth(...values: f64[]): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.setUTCMonth`

```ts
setUTCMonth(...values: f64[]): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.setSeconds`

```ts
setSeconds(...values: f64[]): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.setUTCSeconds`

```ts
setUTCSeconds(...values: f64[]): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.setTime`

```ts
setTime(time: f64): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.toISOString`

```ts
toISOString(): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests. An invalid date throws `RangeError` with code
`ERR_DATE_INVALID`.

### `Date.prototype.toJSON`

```ts
toJSON(): string;
```

The text of `toISOString`, whose error it throws for an invalid date (JD-034).

### `Date.prototype.toString`

```ts
toString(): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests. The name of the zone in brackets is the English one of
CLDR, `Central European Standard Time`, or `GMT+03:00` for a zone without a name.

### `Date.prototype.toDateString`

```ts
toDateString(): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.toTimeString`

```ts
toTimeString(): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.toUTCString`

```ts
toUTCString(): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.toLocaleDateString`

```ts
toLocaleDateString(locales?: string | string[], options?: Intl.DateTimeFormatOptions): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.toLocaleString`

```ts
toLocaleString(locales?: string | string[], options?: Intl.DateTimeFormatOptions): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.toLocaleTimeString`

```ts
toLocaleTimeString(locales?: string | string[], options?: Intl.DateTimeFormatOptions): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.valueOf`

```ts
valueOf(): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.
