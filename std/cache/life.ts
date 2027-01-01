// How long a result of `cached` lasts (`contracts/api-cache.md`), with the profiles of `cacheLife` of Next.js.
import { i64 } from "../num/convert.ts";
import { Duration } from "../time/duration.ts";
import { programSetting } from "./native.ts";

/** How long a cached result is good: a profile by its name, or its three times. */
export type CacheLife =
  | "seconds"
  | "minutes"
  | "hours"
  | "days"
  | "weeks"
  | "max"
  | { stale?: Duration; revalidate?: Duration; expire?: Duration }
  | { profile: string };

/** The nanoseconds that a client uses a result without asking, those after which it is made again, and its last ones. */
export interface Life {
  readonly stale: i64;
  readonly revalidate: i64;
  readonly expire: i64;
}

/** The times of `one`, or those of `other` that are shorter. */
export function shorter(one: Life, other: Life): Life {
  return {
    stale: other.stale < one.stale ? other.stale : one.stale,
    revalidate: other.revalidate < one.revalidate ? other.revalidate : one.revalidate,
    expire: other.expire < one.expire ? other.expire : one.expire,
  };
}

interface Parts {
  readonly stale: i64 | undefined;
  readonly revalidate: i64 | undefined;
  readonly expire: i64 | undefined;
}

const MICROSECOND: i64 = 1000;
const SECOND: i64 = 1_000_000_000;
const MINUTE: i64 = 60 * SECOND;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;
export const NEVER: i64 = 9_223_372_036_854_775_807;

/** The life of a function that says none, and what one that says a part of it has in the others. */
const USUAL: Life = { stale: 5 * MINUTE, revalidate: 15 * MINUTE, expire: NEVER };

function wrong(code: string, message: string): Error {
  const error = new RangeError(message);
  error.code = code;
  return error;
}

/** The life with those parts. One that expires before it would be made again is made again when it expires. */
function completed({ stale, revalidate, expire }: Parts): Life {
  if ([stale, revalidate, expire].some((part) => part !== undefined && part < 0)) {
    throw wrong("ERR_OUT_OF_RANGE", "No time of a cache life is negative");
  }
  if (revalidate !== undefined && expire !== undefined && expire <= revalidate) {
    throw wrong("ERR_OUT_OF_RANGE", "A cached result expires after the time to make it again");
  }
  const last = expire ?? USUAL.expire;
  const again = revalidate ?? (USUAL.revalidate < last ? USUAL.revalidate : last);
  return {
    stale: stale ?? (USUAL.stale < last ? USUAL.stale : last),
    revalidate: again,
    expire: last,
  };
}

/** A time of `[cache.profiles.<name>]` of `rt.toml`. */
function setting(name: string, part: string): i64 | undefined {
  const written = programSetting(`cache.profiles.${name}.${part}`);
  return written === "" ? undefined : i64.parse(written) * MICROSECOND;
}

function profiled(name: string): Life {
  const parts = {
    stale: setting(name, "stale"),
    revalidate: setting(name, "revalidate"),
    expire: setting(name, "expire"),
  };
  if (parts.stale === undefined && parts.revalidate === undefined && parts.expire === undefined) {
    throw wrong("ERR_CACHE_PROFILE", `\`rt.toml\` has no \`[cache.profiles.${name}]\``);
  }
  return completed(parts);
}

export function lifeOf(life: CacheLife | undefined): Life {
  switch (life) {
    case undefined:
      return USUAL;
    case "seconds":
      return { stale: 30 * SECOND, revalidate: SECOND, expire: MINUTE };
    case "minutes":
      return { stale: 5 * MINUTE, revalidate: MINUTE, expire: HOUR };
    case "hours":
      return { stale: 5 * MINUTE, revalidate: HOUR, expire: DAY };
    case "days":
      return { stale: 5 * MINUTE, revalidate: DAY, expire: 7 * DAY };
    case "weeks":
      return { stale: 5 * MINUTE, revalidate: 7 * DAY, expire: 30 * DAY };
    case "max":
      return { stale: 5 * MINUTE, revalidate: 30 * DAY, expire: 365 * DAY };
    default:
      return "profile" in life
        ? profiled(life.profile)
        : completed({
            stale: life.stale?.totalNanos,
            revalidate: life.revalidate?.totalNanos,
            expire: life.expire?.totalNanos,
          });
  }
}
