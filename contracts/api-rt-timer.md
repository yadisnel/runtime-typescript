# Contract: `rt:timer`

Exports of `rt:timer`.

### `sleep`

```ts
function sleep(d: Duration | i64, signal?: AbortSignal): Promise<void>;
```

Number arguments are milliseconds, here and in the rest of the module. The wait goes on to the next whole millisecond, so
it never ends early; a negative time is 0. When `signal` aborts first, it frees the timer at once and rejects with the
reason of the signal.

### `timeout`

```ts
function timeout<T>(p: Promise<T>, d: Duration | i64): Promise<T>;
```

Rejects with `TimeoutError` (`code` `ERR_TIMEOUT`) when `d` elapses. `p` goes on, and what it gives is ignored.

### `withTimeout`

```ts
function withTimeout<T>(d: Duration | i64, f: (signal: AbortSignal) => Promise<T>): Promise<T>;
```

Passes an `AbortSignal` that aborts at the deadline. The promise rejects with a `TimeoutError`, which is also the reason of
the signal, without waiting for `f` to end.

### `interval`

```ts
function interval(d: Duration | i64, signal?: AbortSignal): AsyncIterable<i64>;
```

Gives the number of each tick, from 1, at that many times `d` from the first request. When the loop comes late, it gets
the last tick whose time has passed at once, and those before it are lost: a jump in the numbers says how many. The
shortest time is 1 ms. When `signal` aborts, the loop throws the reason of the signal.

### `debounce`

```ts
function debounce<A extends unknown[]>(f: (...a: A) => void, d: Duration | i64): Debounced<A>;
```

Calls `f` when `d` passes without another call, with the arguments of the last one. Per core. `cancel()` forgets the call
that waits and `flush()` makes it now; without one, neither does anything.

### `throttle`

```ts
function throttle<A extends unknown[]>(f: (...a: A) => void, d: Duration | i64): Throttled<A>;
```

Calls `f` at once and then at most once in each `d`, at its end, with the arguments of the last call that came in it. Per
core. `cancel()` forgets the call that waits and the period, so the next call is made at once.

### `retry`

```ts
function retry<T>(f: (attempt: i32) => Promise<T>, options?: { attempts?: i32; backoff?: "fixed" | "exponential"; base?: Duration; max?: Duration; jitter?: boolean; retryIf?: (e: Error) => boolean; signal?: AbortSignal }): Promise<T>;
```

Defaults: 3 attempts, exponential from 100 ms to 10 s with full jitter: each wait is a time at random from 0 to that of the
attempt. `attempt` starts at 1. It rejects with the last error of `f`, at once when `retryIf` returns `false`. When
`signal` aborts, no attempt starts, the wait ends and it rejects with the reason of the signal.

### `deadline`

```ts
function deadline(d: Duration | i64): AbortSignal;
```

Same as `AbortSignal.timeout`, accepting a `Duration`: the reason is a `DOMException` with the name `TimeoutError`.

### `TimeoutError`

```ts
class TimeoutError extends Error { code: "ERR_TIMEOUT"; }
```

What `timeout` and `withTimeout` reject with. Its `name` is `TimeoutError`.
