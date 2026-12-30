// What the log says of the requests of a folder (033 FR-010). The server writes the line when the answer has ended, with
// its status and the bytes that went to the client.
import type { Ctx } from "./context.ts";
import { type Middleware, middleware } from "./middleware.ts";

type LogLevel = "trace" | "debug" | "info" | "warn" | "error" | "fatal";

/** The levels, each one in the place of its number. */
const LEVELS: readonly LogLevel[] = ["trace", "debug", "info", "warn", "error", "fatal"];
/** The number of no line. */
const NONE = -1;

/** Which requests leave a line in the log. */
export interface RequestLogOptions {
  /** The level of the lines; `info` when it is not given. */
  readonly level?: LogLevel;
  /** Whether a request leaves no line. */
  readonly skip?: (ctx: Ctx) => boolean;
}

/**
 * Gives the requests of a folder a line in the log, also where `log.requests` of `rt.toml` is `false`.
 * @example
 * ```ts
 * export const lines = requestLog({ level: "debug", skip: (ctx) => ctx.url.pathname === "/health" });
 * ```
 */
export function requestLog({ level = "info", skip }: RequestLogOptions = {}): Middleware {
  const own = LEVELS.indexOf(level);
  return middleware((ctx, next) => {
    ctx.log$(skip?.(ctx) === true ? NONE : own);
    return next();
  });
}
