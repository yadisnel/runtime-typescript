// The time that a request has (033 FR-009, D-035).
import type { Duration } from "../time/duration.ts";
import { type Middleware, middleware } from "./middleware.ts";
import { wholeOf } from "./native.ts";

/**
 * Gives the requests of a folder the time `d`, in place of `limits.request_timeout`.
 * @example
 * ```ts
 * import { Duration } from "rt:time";
 * export const reports = requestTimeout(Duration.minutes(2));
 * ```
 */
export function requestTimeout(d: Duration): Middleware {
  if (d.totalNanos <= 0) {
    throw new RangeError("The time of a request is more than zero");
  }
  // A part of a millisecond is one more.
  const millis = wholeOf(Math.ceil(d.totalMillis()));
  return middleware((ctx, next) => {
    ctx.limit$(millis);
    return next();
  });
}
