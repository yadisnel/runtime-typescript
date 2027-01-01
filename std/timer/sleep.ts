import { onAborted } from "../sync/aborted.ts";
import type { Duration } from "../time/duration.ts";
import { TimeoutError } from "./errors.ts";
import { nanosOf, runAt, timeIn } from "./wait.ts";

/** Waits until the clock is at `time`, or rejects with the reason of `signal`. `isApart` is that of `runAt`. */
export async function sleepUntil(
  time: i64,
  signal: AbortSignal | undefined,
  isApart: boolean = false,
): Promise<void> {
  signal?.throwIfAborted();
  const { promise, resolve, reject } = Promise.withResolvers<void>();
  const cancel = runAt(time, () => resolve(), isApart);
  const forget = onAborted(signal, () => {
    cancel();
    reject(signal?.reason);
  });
  try {
    await promise;
  } finally {
    forget();
  }
}

/**
 * Waits for `d`, or until the signal aborts.
 * @example
 * ```ts
 * import { Duration } from "rt:time";
 * await sleep(5);
 * await sleep(Duration.millis(5));
 * ```
 */
export function sleep(d: Duration | i64, signal?: AbortSignal): Promise<void> {
  return sleepUntil(timeIn(nanosOf(d)), signal);
}

function late(d: Duration | i64): TimeoutError {
  return new TimeoutError(`Nothing came in ${typeof d === "object" ? d.toString() : `${d}ms`}`);
}

/** The value of `p`, unless the time ends first: `ended` runs then with the error. */
async function within<T>(p: Promise<T>, d: Duration | i64, ended: (error: Error) => void): Promise<
  T
> {
  const { promise, reject } = Promise.withResolvers<T>();
  const cancel = runAt(timeIn(nanosOf(d)), () => {
    const error = late(d);
    reject(error);
    ended(error);
  });
  try {
    return await Promise.race([p, promise]);
  } finally {
    cancel();
  }
}

/**
 * The result of a promise, or a `TimeoutError` when it takes longer than `d`. What it was doing goes on.
 * @example
 * ```ts
 * const name = await timeout(Promise.resolve("Ada"), 1_000);
 * console.log(name); // Ada
 * ```
 */
export function timeout<T>(p: Promise<T>, d: Duration | i64): Promise<T> {
  return within(p, d, () => {});
}

/**
 * The result of `f`, whose signal aborts when it takes longer than `d`.
 * @example
 * ```ts
 * const name = await withTimeout(1_000, async (signal) => (signal.aborted ? "late" : "Ada"));
 * console.log(name); // Ada
 * ```
 */
export async function withTimeout<T>(
  d: Duration | i64,
  f: (signal: AbortSignal) => Promise<T>,
): Promise<T> {
  const controller = new AbortController();
  return await within(f(controller.signal), d, (error) => controller.abort(error));
}

/**
 * A signal that aborts after `d`.
 * @example
 * ```ts
 * const signal = deadline(1);
 * await sleep(20);
 * console.log(signal.aborted); // true
 * ```
 */
export function deadline(d: Duration | i64): AbortSignal {
  const controller = new AbortController();
  runAt(
    timeIn(nanosOf(d)),
    () => {
      controller.abort(
        new DOMException("The operation was aborted due to timeout", "TimeoutError"),
      );
    },
    true,
  );
  return controller.signal;
}
