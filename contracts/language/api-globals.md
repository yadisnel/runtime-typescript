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

Each call of a method of `console` gives its lines to the runtime in one piece (`rt_console_write`, 010), so the lines of
two cores never mix inside a line. The log (038 FR-008) takes the place of the direct write to the stream.

### `console.log`

```ts
log(...data: unknown[]): void;
```

Writes the text of the arguments to the standard output. The text is that of `util.format` of the reference engine for
primitives, arrays, maps, sets, dates, errors and plain objects: a first argument that is a string may have `%s`, `%d`, `%i`, `%f`,
`%j`, `%o`, `%O`, `%c` and `%%`, and the others are written as `util.inspect` does, two levels deep, in lines of up to 80
columns. An object of a class is written without the name of the class (JD-062).

### `console.info`

```ts
info(...data: unknown[]): void;
```

The same as `console.log`.

### `console.warn`

```ts
warn(...data: unknown[]): void;
```

The same as `console.log`, to the standard error.

### `console.error`

```ts
error(...data: unknown[]): void;
```

The same as `console.log`, to the standard error.

### `console.debug`

```ts
debug(...data: unknown[]): void;
```

The same as `console.log`.

### `console.trace`

```ts
trace(...data: unknown[]): void;
```

Writes `Trace: `, the text of the arguments and the frames of the caller to the standard error.

### `console.assert`

```ts
assert(condition?: boolean, ...data: unknown[]): void;
```

When `condition` is false or missing, writes `Assertion failed` and the arguments to the standard error.

### `console.count`

```ts
count(label?: string): void;
```

Writes `label: n` to the standard output, `n` being how many calls had that label in the core. The label is `default`
without one, as in the methods that follow.

### `console.countReset`

```ts
countReset(label?: string): void;
```

Takes the counter of `label` back to 0. It warns when there is none.

### `console.time`

```ts
time(label?: string): void;
```

Starts the timer `label`. It warns when it is started already.

### `console.timeEnd`

```ts
timeEnd(label?: string): void;
```

Writes `label: 1.234ms` to the standard output, the time since the timer `label` was started, and ends it. The unit goes from
`ms` to `h:mm:ss.mmm` as in the reference engine. It warns when there is no such timer.

### `console.timeLog`

```ts
timeLog(label?: string, ...data: unknown[]): void;
```

The same as `console.timeEnd`, with the arguments after the time, and the timer goes on.

### `console.group`

```ts
group(...data: unknown[]): void;
```

Writes the arguments, when there are any, as `console.log` does. The lines written from then on in the core start two
columns further in.

### `console.groupEnd`

```ts
groupEnd(): void;
```

Ends the innermost group.

### `console.table`

```ts
table(tabularData?: unknown, properties?: string[]): void;
```

Writes a table to the standard output: a row for each element or property of `tabularData`, and a column for each property
of the rows, or for those in `properties`. A value that is no object is written as `console.log` does.

### `console.dir`

```ts
dir(item?: unknown, options?: { depth?: number | null }): void;
```

Writes `item` as `util.inspect` does, to the standard output, `depth` levels deep: all of them with `null`.
