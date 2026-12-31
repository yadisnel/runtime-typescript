// Reads the beacons of the browsers, which anybody may send: with a limit for the bytes of each one and another for how many a
// client sends.
import { Duration } from "../time/duration.ts";
import { beacons, type PatternOf } from "./beacons.ts";
import type { Ctx } from "./context.ts";
import { HttpError } from "./http_error.ts";
import { programSetting } from "./native.ts";
import { limiter } from "./rate_limit.ts";
import { ValidationError } from "./texts.ts";
import { validate } from "./validated.ts";

/** What is before every address that the browser sees, and the router does not. */
const BASE = programSetting("routing.base_path").replace(/\/+$/, "");
const NO_CONTENT = 204;
const BAD_REQUEST = 400;
const NOT_ALLOWED = 405;

/** How much a client may send. */
export interface BeaconLimits {
  /** The bytes of a beacon. */
  readonly bytes: i64;
  /** The beacons of a client in a minute. */
  readonly perMinute: i32;
}

/** The value of a beacon. `sendBeacon` sends a text, so its type says nothing. */
function read<T>(text: string): T {
  try {
    return validate<T>(JSON.parse(text));
  } catch (error) {
    if (error instanceof SyntaxError || error instanceof ValidationError) {
      throw new HttpError(BAD_REQUEST, "The beacon has another form", { cause: error });
    }
    throw error;
  }
}

/** The path for the router of the page of a beacon, without what a client may have put after it. */
export function pathOf(text: string): string {
  const [path = ""] = text.split(/[?#]/);
  // The first page of a site may have the address of its base, with no bar at the end.
  const own = path === BASE || path.startsWith(`${BASE}/`) ? path.slice(BASE.length) : path;
  return own.startsWith("/") ? own : "/";
}

/** Gives `use` the beacons that come to `path`. */
export function receive<T>(
  path: string,
  { bytes, perMinute }: BeaconLimits,
  use: (beacon: T, ctx: Ctx, patternOf: PatternOf) => void,
): void {
  const limited = limiter({ limit: perMinute, window: Duration.minutes(1) });
  beacons.set(path, async (ctx, patternOf) => {
    ctx.route$(path, []);
    if (ctx.method !== "POST") {
      throw new HttpError(NOT_ALLOWED, "POST only", { headers: [["allow", "POST"]] });
    }
    limited(ctx);
    ctx.limitBody$(bytes);
    await ctx.whole$();
    use(read<T>(await ctx.req.text()), ctx, patternOf);
    return new Response(null, { status: NO_CONTENT, headers: [["cache-control", "no-store"]] });
  });
}
