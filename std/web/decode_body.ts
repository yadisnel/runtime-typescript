// The compressed bodies of the requests that a folder takes (033 FR-016).
import type { ContentEncoding } from "./coding.ts";
import { type Middleware, middleware } from "./middleware.ts";

/**
 * Lets the requests of a folder have a body in one of `codings`, which its handlers read without the coding.
 * @example
 * ```ts
 * export const packed = decodeBody(["gzip"]);
 * ```
 */
export function decodeBody(codings: readonly ContentEncoding[]): Middleware {
  return middleware((ctx, next) => {
    ctx.decodeBody$(codings);
    return next();
  });
}
