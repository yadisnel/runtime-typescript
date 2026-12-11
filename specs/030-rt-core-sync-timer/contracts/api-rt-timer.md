# Contract: `rt:timer`

Exports of `rt:timer`.

### `sleep`

```ts
function sleep(d: Duration | i64, signal?: AbortSignal): Promise<void>;
```

Number arguments are milliseconds; the timer lives on the current core's timer wheel.

### `timeout`

```ts
function timeout<T>(p: Promise<T>, d: Duration | i64): Promise<T>;
```

Rejects with `TimeoutError` (`code` `ERR_TIMEOUT`) when `d` elapses.

### `withTimeout`

```ts
function withTimeout<T>(d: Duration | i64, f: (signal: AbortSignal) => Promise<T>): Promise<T>;
```

Passes an `AbortSignal` that aborts at the deadline.

### `interval`

```ts
function interval(d: Duration | i64, signal?: AbortSignal): AsyncIterable<i64>;
```

Ticks without drift; missed ticks are skipped and counted.

### `debounce`

```ts
function debounce<A extends unknown[]>(f: (...a: A) => void, d: Duration | i64): Debounced<A>;
```

Per core. `Debounced` has `cancel()` and `flush()`.

### `throttle`

```ts
function throttle<A extends unknown[]>(f: (...a: A) => void, d: Duration | i64): Throttled<A>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `retry`

```ts
function retry<T>(f: (attempt: i32) => Promise<T>, options?: { attempts?: i32; backoff?: "fixed" | "exponential"; base?: Duration; max?: Duration; jitter?: boolean; retryIf?: (e: Error) => boolean; signal?: AbortSignal }): Promise<T>;
```

Defaults: 3 attempts, exponential from 100 ms to 10 s with full jitter.

### `deadline`

```ts
function deadline(d: Duration | i64): AbortSignal;
```

Same as `AbortSignal.timeout`, accepting a `Duration`.

### `TimeoutError`

```ts
class TimeoutError extends Error { code: "ERR_TIMEOUT"; }
```

Behaviour as described; errors carry the stable codes of this specification.
