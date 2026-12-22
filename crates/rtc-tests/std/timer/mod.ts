// The exports of `rt:timer` as its contracts declare them, for the programs of the suites until `std/timer` exists.

import type { Duration } from "rt:time";

export declare function sleep(d: Duration | i64, signal?: AbortSignal): Promise<void>;

export declare function timeout<T>(p: Promise<T>, d: Duration | i64): Promise<T>;

export declare function withTimeout<T>(d: Duration | i64, f: (signal: AbortSignal) => Promise<T>): Promise<T>;

export declare function interval(d: Duration | i64, signal?: AbortSignal): AsyncIterable<i64>;

export declare function debounce<A extends unknown[]>(f: (...a: A) => void, d: Duration | i64): Debounced<A>;

export declare function throttle<A extends unknown[]>(f: (...a: A) => void, d: Duration | i64): Throttled<A>;

export declare function retry<T>(f: (attempt: i32) => Promise<T>, options?: { attempts?: i32; backoff?: "fixed" | "exponential"; base?: Duration; max?: Duration; jitter?: boolean; retryIf?: (e: Error) => boolean; signal?: AbortSignal }): Promise<T>;

export declare function deadline(d: Duration | i64): AbortSignal;

export declare class TimeoutError extends Error { code: "ERR_TIMEOUT"; }

// What the contracts name and do not declare.

export interface Debounced<A extends unknown[]> { (...a: A): void; cancel(): void; flush(): void }
export interface Throttled<A extends unknown[]> { (...a: A): void; cancel(): void }
