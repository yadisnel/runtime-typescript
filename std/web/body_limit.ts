// How long the bodies of the requests are (033 FR-009, D-035).
import { type Middleware, middleware } from "./middleware.ts";

/** `bytes`, which is a right limit for a body. */
export function checkedLimit(bytes: i64): i64 {
  if (bytes <= 0) {
    throw new RangeError("The limit of a body is more than zero");
  }
  return bytes;
}

/**
 * Lets the requests of a folder have a body of up to `bytes`, in place of `limits.body`.
 * @example
 * ```ts
 * export const uploads = bodyLimit(50 * 1024 * 1024);
 * ```
 */
export function bodyLimit(bytes: i64): Middleware {
  checkedLimit(bytes);
  return middleware((ctx, next) => {
    ctx.limitBody$(bytes);
    return next();
  });
}
