// `rateLimit` of `rt:http` (033 FR-010): how many requests a client may make in a time.
import { monotonicNanos } from "../time/clock.ts";
import type { Duration } from "../time/duration.ts";
import type { Ctx } from "./context.ts";
import { HttpError } from "./http_error.ts";
import { type Middleware, middleware } from "./middleware.ts";

const TOO_MANY = 429;
const MILLIS_IN_A_SECOND = 1000;
const NANOS_IN_A_MILLI = 1_000_000;
/** The clients that a core remembers. With more of them, it forgets the one that has gone longest without a request. */
const MOST_CLIENTS = 100_000;
/** The groups of an IPv6 address that are of the network of a client, which has all the addresses of it. */
const NETWORK_GROUPS = 4;
const GROUPS = 8;

/** How many requests a client may make, and how the clients are told apart. */
export interface RateLimitOptions {
  /** How many requests a client may make in `window`. */
  limit: i32;
  window: Duration;
  /** What tells a client from another: by default its address, or its network when the address is of IPv6. */
  key?: (ctx: Ctx) => string;
  /** Where the requests are counted: each core counts its own, and lets through its part of `limit`. */
  backend?: "core";
}

/** The requests that a client has left at a moment. */
interface Bucket {
  readonly left: number;
  readonly at: number;
}

function groupsOf(text: string): string[] {
  return text === "" ? [] : text.split(":");
}

/** The client of an address: a person with IPv6 has a whole network, and may use another address in each request. */
function clientOf(address: string): string {
  if (!address.includes(":") || address.includes(".")) {
    return address;
  }
  const [start = "", end] = address.split("::");
  const first = groupsOf(start);
  if (end !== undefined) {
    const last = groupsOf(end);
    while (first.length + last.length < GROUPS) {
      first.push("0");
    }
    first.push(...last);
  }
  return first.slice(0, NETWORK_GROUPS).join(":");
}

/** The requests that the clients of a core have left. The ones that have gone longest without a request are the first. */
class Buckets {
  readonly #buckets = new Map<string, Bucket>();
  readonly #most: number;
  /** In how many milliseconds a client gets a request back. */
  readonly #each: number;

  constructor(most: number, each: number) {
    this.#most = most;
    this.#each = each;
  }

  /** Takes a request from the client `key`. Gives the milliseconds until it has one, 0 when it had. */
  take(key: string, now: number): number {
    this.#forget(now);
    const bucket = this.#buckets.get(key);
    const before = bucket === undefined ? this.#most : this.#left(bucket, now);
    const left = before < 1 ? before : before - 1;
    this.#buckets.delete(key);
    this.#buckets.set(key, { left, at: now });
    return before < 1 ? (1 - before) * this.#each : 0;
  }

  #left({ left, at }: Bucket, now: number): number {
    return Math.min(this.#most, left + (now - at) / this.#each);
  }

  /** Forgets the first clients that have all their requests again, and one more when there is no room. */
  #forget(now: number): void {
    for (const [key, bucket] of this.#buckets) {
      if (this.#buckets.size < MOST_CLIENTS && this.#left(bucket, now) < this.#most) {
        return;
      }
      this.#buckets.delete(key);
    }
  }
}

/** What takes a request from the client of a `Ctx`, and throws the 429 of `rateLimit` when it has none left. */
export function limiter(options: RateLimitOptions): (ctx: Ctx) => void {
  const { limit, window, key = (ctx: Ctx) => clientOf(ctx.ip) } = options;
  const millis = window.totalMillis();
  if (limit < 1 || millis <= 0) {
    throw new RangeError("A client may make at least one request, in a time of more than zero");
  }
  let buckets: Buckets | undefined;
  return (ctx) => {
    if (buckets === undefined) {
      const part = limit / ctx.cores$();
      buckets = new Buckets(Math.max(1, part), millis / part);
    }
    const wait = buckets.take(key(ctx), Number(monotonicNanos()) / NANOS_IN_A_MILLI);
    if (wait > 0) {
      const seconds = `${Math.ceil(wait / MILLIS_IN_A_SECOND)}`;
      throw new HttpError(TOO_MANY, "Too many requests", { headers: [["retry-after", seconds]] });
    }
  };
}

/**
 * Answers with a 429, and with `Retry-After`, a client that makes more than `limit` requests in `window`. The requests
 * that it has made come back to it little by little.
 * @example
 * ```ts
 * import { Duration } from "rt:time";
 * export const signIns = rateLimit({ limit: 5, window: Duration.minutes(1) });
 * ```
 */
export function rateLimit(options: RateLimitOptions): Middleware {
  const take = limiter(options);
  return middleware((ctx, next) => {
    take(ctx);
    return next();
  });
}
