# Contract: global functions and `console`

Global values of the language core.

### `globalThis`

```ts
declare const globalThis: typeof globalThis;
```

Readable; writes are rejected (`strict::global-write`).

### `parseInt`

```ts
function parseInt(s: string, radix?: i32): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `parseFloat`

```ts
function parseFloat(s: string): f64;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `isNaN`

```ts
function isNaN(n: f64): boolean;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `isFinite`

```ts
function isFinite(n: f64): boolean;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `encodeURI`

```ts
function encodeURI(s: string): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `encodeURIComponent`

```ts
function encodeURIComponent(s: string | f64 | boolean): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `decodeURI`

```ts
function decodeURI(s: string): string;
```

`URIError` on malformed sequences.

### `decodeURIComponent`

```ts
function decodeURIComponent(s: string): string;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `queueMicrotask`

```ts
function queueMicrotask(f: () => void): void;
```

Runs on the current core's microtask queue.

### `structuredClone`

```ts
function structuredClone<T>(value: T): T;
```

Deep copy generated per type; for serializable types (015 contract); `DataCloneError` (a `TypeError` with code `ERR_NOT_CLONEABLE`) otherwise.

### `setTimeout`

```ts
function setTimeout<A extends unknown[]>(handler: (...args: A) => void, timeout?: number, ...args: A): number;
function setTimeout(handler: (value: void) => void, timeout?: number): number;
```

Timer on the current core (030); the callback runs on that core. The result is the number that names the timer. The
second signature takes the `resolve` of a promise, whose value may be left out. A text to run is not a callback: rt
has no code evaluation (003).

### `clearTimeout`

```ts
function clearTimeout(id: number | undefined): void;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `setInterval`

```ts
function setInterval<A extends unknown[]>(handler: (...args: A) => void, timeout?: number, ...args: A): number;
function setInterval(handler: (value: void) => void, timeout?: number): number;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `clearInterval`

```ts
function clearInterval(id: number | undefined): void;
```

ECMAScript 2025 semantics, checked by the selected test262 tests.

### `console.log`

```ts
log(...args: unknown[]): void;
```

Formats like the reference engine's `util.format` for primitives, arrays and plain objects; `log`, `info`, `debug` write to standard output, the others to standard error; each line goes through the core's log buffer (038) so lines of different cores never interleave inside a line.

### `console.info`

```ts
info(...args: unknown[]): void;
```

Formats like the reference engine's `util.format` for primitives, arrays and plain objects; `log`, `info`, `debug` write to standard output, the others to standard error; each line goes through the core's log buffer (038) so lines of different cores never interleave inside a line.

### `console.warn`

```ts
warn(...args: unknown[]): void;
```

Formats like the reference engine's `util.format` for primitives, arrays and plain objects; `log`, `info`, `debug` write to standard output, the others to standard error; each line goes through the core's log buffer (038) so lines of different cores never interleave inside a line.

### `console.error`

```ts
error(...args: unknown[]): void;
```

Formats like the reference engine's `util.format` for primitives, arrays and plain objects; `log`, `info`, `debug` write to standard output, the others to standard error; each line goes through the core's log buffer (038) so lines of different cores never interleave inside a line.

### `console.debug`

```ts
debug(...args: unknown[]): void;
```

Formats like the reference engine's `util.format` for primitives, arrays and plain objects; `log`, `info`, `debug` write to standard output, the others to standard error; each line goes through the core's log buffer (038) so lines of different cores never interleave inside a line.

### `console.trace`

```ts
trace(...args: unknown[]): void;
```

Formats like the reference engine's `util.format` for primitives, arrays and plain objects; `log`, `info`, `debug` write to standard output, the others to standard error; each line goes through the core's log buffer (038) so lines of different cores never interleave inside a line.

### `console.assert`

```ts
assert(...args: unknown[]): void;
```

Formats like the reference engine's `util.format` for primitives, arrays and plain objects; `log`, `info`, `debug` write to standard output, the others to standard error; each line goes through the core's log buffer (038) so lines of different cores never interleave inside a line.

### `console.count`

```ts
count(...args: unknown[]): void;
```

Formats like the reference engine's `util.format` for primitives, arrays and plain objects; `log`, `info`, `debug` write to standard output, the others to standard error; each line goes through the core's log buffer (038) so lines of different cores never interleave inside a line.

### `console.countReset`

```ts
countReset(...args: unknown[]): void;
```

Formats like the reference engine's `util.format` for primitives, arrays and plain objects; `log`, `info`, `debug` write to standard output, the others to standard error; each line goes through the core's log buffer (038) so lines of different cores never interleave inside a line.

### `console.time`

```ts
time(...args: unknown[]): void;
```

Formats like the reference engine's `util.format` for primitives, arrays and plain objects; `log`, `info`, `debug` write to standard output, the others to standard error; each line goes through the core's log buffer (038) so lines of different cores never interleave inside a line.

### `console.timeEnd`

```ts
timeEnd(...args: unknown[]): void;
```

Formats like the reference engine's `util.format` for primitives, arrays and plain objects; `log`, `info`, `debug` write to standard output, the others to standard error; each line goes through the core's log buffer (038) so lines of different cores never interleave inside a line.

### `console.timeLog`

```ts
timeLog(...args: unknown[]): void;
```

Formats like the reference engine's `util.format` for primitives, arrays and plain objects; `log`, `info`, `debug` write to standard output, the others to standard error; each line goes through the core's log buffer (038) so lines of different cores never interleave inside a line.

### `console.group`

```ts
group(...args: unknown[]): void;
```

Formats like the reference engine's `util.format` for primitives, arrays and plain objects; `log`, `info`, `debug` write to standard output, the others to standard error; each line goes through the core's log buffer (038) so lines of different cores never interleave inside a line.

### `console.groupEnd`

```ts
groupEnd(...args: unknown[]): void;
```

Formats like the reference engine's `util.format` for primitives, arrays and plain objects; `log`, `info`, `debug` write to standard output, the others to standard error; each line goes through the core's log buffer (038) so lines of different cores never interleave inside a line.

### `console.table`

```ts
table(...args: unknown[]): void;
```

Formats like the reference engine's `util.format` for primitives, arrays and plain objects; `log`, `info`, `debug` write to standard output, the others to standard error; each line goes through the core's log buffer (038) so lines of different cores never interleave inside a line.

### `console.dir`

```ts
dir(...args: unknown[]): void;
```

Formats like the reference engine's `util.format` for primitives, arrays and plain objects; `log`, `info`, `debug` write to standard output, the others to standard error; each line goes through the core's log buffer (038) so lines of different cores never interleave inside a line.
