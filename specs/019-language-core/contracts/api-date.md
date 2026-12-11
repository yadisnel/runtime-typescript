# Contract: `Date`

ECMAScript `Date`; `rt:time` (028) is the richer API.

### `Date`

```ts
constructor(value?: f64 | string | Date); constructor(year: i32, month: i32, day?: i32, hours?: i32, minutes?: i32, seconds?: i32, ms?: i32);
```

Time zone from `TZ` read once at startup, UTC by default (JD-012); zone data embedded from IANA (028).

### `Date.now`

```ts
static now(): f64;
```

The core's cached clock, refreshed every reactor iteration, with millisecond resolution.

### `Date.parse`

```ts
static parse(s: string): f64;
```

ISO 8601 and the formats ECMAScript requires; other formats return `NaN`.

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

ECMAScript 2025 semantics, checked by the selected test262 tests.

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

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.toJSON`

```ts
toJSON(): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `Date.prototype.toString`

```ts
toString(): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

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
