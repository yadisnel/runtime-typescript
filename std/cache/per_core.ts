import { retyped } from "../lang/native.ts";
// The functions of `cache` (037 FR-003).
import type { Duration } from "../time/duration.ts";
import { LruCache, type LruOptions, type LruStats } from "./lru.ts";

export { redis } from "./remote.ts";

/** What each named cache of this core has done, for the metrics of the program. */
export const stats$: Map<string, () => LruStats> = new Map();

/**
 * A cache with a name. Each core makes its own the first time that it asks for it.
 * @example
 * ```ts
 * const names = cache.local<number, string>("example-names", { maxEntries: 100 });
 * names().set(1, "Ada");
 * console.log(names().get(1)); // Ada
 * ```
 */
export function local<K, V>(name: string, options: LruOptions<V>): () => LruCache<K, V> {
  let own: LruCache<K, V> | null = null;
  return () => {
    if (own === null) {
      if (stats$.has(name)) {
        throw new Error(`There is another cache with the name \`${name}\``);
      }
      const made = new LruCache<K, V>(options);
      stats$.set(name, () => made.stats());
      own = made;
    }
    return own;
  };
}

/** How long `cache.memo` keeps the results of a function, and how many. */
export interface MemoOptions<A extends unknown[], K> {
  /** How long a result is good. */
  ttl: Duration;
  maxEntries?: i64;
  /** What tells a call from another: its arguments by default. */
  key?: (...args: A) => K;
}

/**
 * `f` with its results kept in this core. The calls that come together with the same key wait for one result.
 * @example
 * ```ts
 * import { Duration } from "rt:time";
 * const double = cache.memo(async (n: number) => n * 2, { ttl: Duration.minutes(1), maxEntries: 100 });
 * console.log(await double(4)); // 8
 * ```
 */
export function memo<A extends unknown[], R, K = A>(
  f: (...args: A) => Promise<R>,
  { ttl, maxEntries, key }: MemoOptions<A, K>,
): (...args: A) => Promise<R> {
  const results = new LruCache<K, R>(maxEntries === undefined ? { ttl } : { ttl, maxEntries });
  return (...args) =>
    results.getOrLoad(key === undefined ? retyped<A, K>(args) : key(...args), () => f(...args));
}
