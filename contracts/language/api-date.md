# Contract: `Date`

ECMAScript `Date`; `rt:time` is the richer API.

### `Date`

```ts
constructor(value?: number | string | Date); constructor(year: number, month: number, day?: number, hours?: number, minutes?: number, seconds?: number, ms?: number);
```

Time zone from `TZ` read once at startup, UTC by default (JD-012) and for a name that the IANA database does not have;
zone data embedded from IANA. A local time that the clocks jump over is read with the offset before the change, and
one that they show twice is the first. A field that is `undefined` makes the date invalid, and one that is missing has the
value of the standard.

### `Date.now`

```ts
static now(): number;
```

The core's cached clock, refreshed every reactor iteration, with millisecond resolution: it stays the same while
synchronous code runs.

### `Date.parse`

```ts
static parse(s: string): number;
```

The date-time format of ECMAScript, a subset of ISO 8601, with any number of digits in the fraction of a second, and the
formats of `toString` and `toUTCString`; other texts return `NaN` (JD-040).

### `Date.UTC`

```ts
static UTC(year: number, month?: number, day?: number, hours?: number, minutes?: number, seconds?: number, ms?: number): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.getDate`

```ts
getDate(): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.getUTCDate`

```ts
getUTCDate(): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.getDay`

```ts
getDay(): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.getUTCDay`

```ts
getUTCDay(): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.getFullYear`

```ts
getFullYear(): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.getUTCFullYear`

```ts
getUTCFullYear(): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.getHours`

```ts
getHours(): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.getUTCHours`

```ts
getUTCHours(): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.getMilliseconds`

```ts
getMilliseconds(): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.getUTCMilliseconds`

```ts
getUTCMilliseconds(): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.getMinutes`

```ts
getMinutes(): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.getUTCMinutes`

```ts
getUTCMinutes(): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.getMonth`

```ts
getMonth(): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.getUTCMonth`

```ts
getUTCMonth(): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.getSeconds`

```ts
getSeconds(): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.getUTCSeconds`

```ts
getUTCSeconds(): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.getTime`

```ts
getTime(): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.getTimezoneOffset`

```ts
getTimezoneOffset(): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests (JD-042).

### `Date.prototype.setDate`

```ts
setDate(...values: number[]): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.setUTCDate`

```ts
setUTCDate(...values: number[]): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.setFullYear`

```ts
setFullYear(...values: number[]): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.setUTCFullYear`

```ts
setUTCFullYear(...values: number[]): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.setHours`

```ts
setHours(...values: number[]): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.setUTCHours`

```ts
setUTCHours(...values: number[]): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.setMilliseconds`

```ts
setMilliseconds(...values: number[]): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.setUTCMilliseconds`

```ts
setUTCMilliseconds(...values: number[]): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.setMinutes`

```ts
setMinutes(...values: number[]): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.setUTCMinutes`

```ts
setUTCMinutes(...values: number[]): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.setMonth`

```ts
setMonth(...values: number[]): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.setUTCMonth`

```ts
setUTCMonth(...values: number[]): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.setSeconds`

```ts
setSeconds(...values: number[]): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.setUTCSeconds`

```ts
setUTCSeconds(...values: number[]): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.setTime`

```ts
setTime(time: number): number;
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

The text of `toISOString`, whose error it throws for an invalid date (JD-041).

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
valueOf(): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.
