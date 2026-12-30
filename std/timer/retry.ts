import { Duration } from "../time/duration.ts";
import { sleep } from "./sleep.ts";

interface RetryOptions {
  attempts?: i32;
  backoff?: "fixed" | "exponential";
  base?: Duration;
  max?: Duration;
  jitter?: boolean;
  retryIf?: (e: Error) => boolean;
  signal?: AbortSignal;
}

const ATTEMPTS: i32 = 3;
const BASE = Duration.millis(100);
const MAX = Duration.seconds(10);

/** The wait after the attempt number `attempt`, without the part at random. */
function pause(attempt: i32, options: RetryOptions): Duration {
  const base = options.base ?? BASE;
  const max = options.max ?? MAX;
  if (options.backoff === "fixed") {
    return base.compare(max) > 0 ? max : base;
  }
  // In numbers, which do not overflow: the double of the double is soon more than a duration may be.
  const millis = Math.min(base.totalMillis() * 2 ** (attempt - 1), max.totalMillis());
  return Duration.millis(millis);
}

/**
 * Calls `f` again when it fails, with a longer wait each time.
 * @example
 * ```ts
 * import { Duration } from "rt:time";
 * const answer = await retry(async (attempt) => {
 *   if (attempt < 2) throw new Error("busy");
 *   return "done";
 * }, { base: Duration.millis(1) });
 * console.log(answer); // done
 * ```
 */
export async function retry<T>(
  f: (attempt: i32) => Promise<T>,
  options: RetryOptions = {},
): Promise<T> {
  const attempts = options.attempts ?? ATTEMPTS;
  const { signal, retryIf } = options;
  for (let attempt: i32 = 1;; attempt += 1) {
    signal?.throwIfAborted();
    try {
      return await f(attempt);
    } catch (error) {
      if (attempt >= attempts || !(error instanceof Error) || retryIf?.(error) === false) {
        throw error;
      }
    }
    const wait = pause(attempt, options);
    await sleep(options.jitter === false ? wait : wait.mul(Math.random()), signal);
  }
}
