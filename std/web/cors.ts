// `cors` of `rt:http` (033 FR-010): which pages of other origins may read the answers of a folder.
import type { Duration } from "../time/duration.ts";
import type { Ctx } from "./context.ts";
import { type Middleware, middleware } from "./middleware.ts";

const ANY = "*";
const NO_CONTENT = 204;
const METHODS = ["GET", "HEAD", "PUT", "POST", "DELETE", "PATCH"];

/** Which pages of other origins may use the answers. */
export interface CorsOptions {
  /** The origins whose pages may read the answers, such as `https://app.example.com`: any of them by default. */
  origin?: string | string[] | ((origin: string) => boolean);
  /** The methods that a page may use. */
  methods?: string[];
  /** The headers that a page may send: by default, the ones that it asks for. */
  headers?: string[];
  /** The headers of an answer that a page may read, besides the ones that it always can. */
  exposeHeaders?: string[];
  /** Whether a page may send the cookies of the user. */
  credentials?: boolean;
  /** How long a browser may keep the answer to a preflight request. */
  maxAge?: Duration;
}

/** An origin with a path or a `/` at its end is equal to none that a browser sends. */
function checked(origin: string): string {
  if (!URL.canParse(origin) || new URL(origin).origin !== origin) {
    throw new TypeError(`'${origin}' is not an origin, such as 'https://app.example.com'`);
  }
  return origin;
}

/** What says whether an origin may read the answers; nothing when any of them may. */
function rule(origin: string | string[] | ((origin: string) => boolean)):
  | ((origin: string) => boolean)
  | undefined {
  if (typeof origin === "function") {
    return origin;
  }
  if (origin === ANY) {
    return undefined;
  }
  const origins = (typeof origin === "string" ? [origin] : origin).map(checked);
  return (asked) => origins.includes(asked);
}

/** The headers of the answer to the preflight request `ctx`. */
function allow(ctx: Ctx, options: CorsOptions): void {
  const { methods = METHODS, headers, maxAge } = options;
  ctx.header("access-control-allow-methods", methods.join(", "));
  const names = headers?.join(", ") ?? ctx.headers.get("access-control-request-headers") ?? "";
  if (names !== "") {
    ctx.header("access-control-allow-headers", names);
  }
  if (maxAge !== undefined) {
    ctx.header("access-control-max-age", `${Math.trunc(maxAge.totalSeconds())}`);
  }
}

/** Whether the page of `origin` may read the answer, with the headers that say so. */
function admit(
  ctx: Ctx,
  options: CorsOptions,
  isAllowed: ((origin: string) => boolean) | undefined,
): boolean {
  if (isAllowed !== undefined) {
    // The answer to another origin is another one, also for what keeps the answers.
    ctx.header("vary", "origin");
  }
  const origin = ctx.headers.get("origin");
  if (origin === null || (isAllowed !== undefined && !isAllowed(origin))) {
    return false;
  }
  ctx.header("access-control-allow-origin", isAllowed === undefined ? ANY : origin);
  if (options.credentials === true) {
    ctx.header("access-control-allow-credentials", "true");
  }
  return true;
}

/**
 * Lets the pages of other origins read the answers of a folder, and answers their preflight requests. With `credentials`,
 * `origin` must say which ones.
 * @example
 * ```ts
 * import { cors } from "rt:http";
 * export const shared = cors({ origin: ["https://app.example.com"], credentials: true });
 * ```
 */
export function cors(options: CorsOptions = {}): Middleware {
  const isAllowed = rule(options.origin ?? ANY);
  if (isAllowed === undefined && options.credentials === true) {
    throw new TypeError("With 'credentials', 'origin' must say which origins may read the answers");
  }
  const exposed = options.exposeHeaders?.join(", ") ?? "";
  return middleware((ctx, next) => {
    const isAdmitted = admit(ctx, options, isAllowed);
    const isPreflight =
      ctx.method === "OPTIONS" &&
      ctx.headers.has("origin") &&
      ctx.headers.has("access-control-request-method");
    if (!isPreflight) {
      if (isAdmitted && exposed !== "") {
        ctx.header("access-control-expose-headers", exposed);
      }
      return next();
    }
    if (options.headers === undefined) {
      ctx.header("vary", "access-control-request-headers");
    }
    if (isAdmitted) {
      allow(ctx, options);
    }
    return ctx.status(NO_CONTENT);
  });
}
