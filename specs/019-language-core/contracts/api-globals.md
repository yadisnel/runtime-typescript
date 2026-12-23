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

Runs `f` after the running code, in the order of the microtasks of the core (009 FR-005). An error that `f` throws is
logged as a rejection that nothing handles (005 FR-015), and the core goes on.

### `structuredClone`

```ts
function structuredClone<T>(value: T): T;
```

A copy of `value` and of everything it reaches, for the serializable types (015 contract). An object that is reached
twice has one copy, so a cycle stays a cycle, and the depth of the value has no limit. A copy is never frozen. The
objects of a class keep their class (JD-061).

A function, a promise, a generator, a symbol or a weak reference anywhere in the value throws a `TypeError` with code
`ERR_NOT_CLONEABLE`.

`rt_clone_list` (010) makes the copies. A `Map` and a `Set` place an object by its address, so `std/lang/globals.ts` makes
the hashes of their copies again.

### `setTimeout`

```ts
function setTimeout<A extends unknown[]>(handler: (...args: A) => void, timeout?: number, ...args: A): number;
function setTimeout(handler: (value: void) => void, timeout?: number): number;
```

Timer on the current core; the callback runs on that core, as code of the request that set it. The result is the number
that names the timer. The second signature takes the `resolve` of a promise, whose value may be left out. A text to run
is not a callback: rt has no code evaluation (003). A call gives the handler four arguments at most, written one by
one: with more, or with `...`, it does not compile, and a closure takes their place.

The delay is in milliseconds, without its fraction. One below 1 or above 2147483647, a `NaN` and one left out are of
1 ms. The timers of a core end in the order of their times, and those of one time in the order they were set. The
microtasks run after each callback. An error of a callback is logged as a rejection that nothing handles (005 FR-015),
and the core goes on. An executable ends when the modules are initialized and no timer is left.

`std/lang/globals.ts` waits for a promise that `rt_timer_wait` settles (010). `rt-abi` keeps the timers of the core. The
runtime gives it, with `timers::set_host` before the cores start, the clock and the function that arms the timer of the
engine for the first one. 030 uses the same boundary.

### `clearTimeout`

```ts
function clearTimeout(id: number | undefined): void;
```

The callback of the timer `id` does not run. `undefined` and a number of no timer do nothing.

### `setInterval`

```ts
function setInterval<A extends unknown[]>(handler: (...args: A) => void, timeout?: number, ...args: A): number;
function setInterval(handler: (value: void) => void, timeout?: number): number;
```

Like `setTimeout`, again and again until `clearInterval`: the next delay starts when the callback is called.

### `clearInterval`

```ts
function clearInterval(id: number | undefined): void;
```

The same function as `clearTimeout`, as in the engines: each one takes the timers of both.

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
