// How long the bodies of the requests are (033 FR-009, D-035).
import { type Middleware, middleware } from "./middleware.ts";

/** Lets the requests of a folder have a body of up to `bytes`, in place of `limits.body`. */
export function bodyLimit(bytes: i64): Middleware {
  if (bytes <= 0) {
    throw new RangeError("The limit of a body is more than zero");
  }
  return middleware((ctx, next) => {
    ctx.limitBody$(bytes);
    return next();
  });
}
