// `rt:timer` (030): waits, limits of time, repetitions and attempts.
export { debounce, type Debounced, throttle, type Throttled } from "./calls.ts";
export { TimeoutError } from "./errors.ts";
export { interval } from "./interval.ts";
export { retry } from "./retry.ts";
export { deadline, sleep, timeout, withTimeout } from "./sleep.ts";
