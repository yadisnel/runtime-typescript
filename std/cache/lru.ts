// `LruCache`: a table and a list of its entries, whose first one is the last that somebody read.
import { HashMap } from "../collections/structures/hashmap.ts";
import { shared } from "../core/as_core.ts";
import { monotonicNanos } from "../time/clock.ts";
import type { Duration } from "../time/duration.ts";

/** The entries that a cache without any limit keeps. */
const USUAL_ENTRIES: i64 = 10_000;
/** The time of an entry that does not expire. */
const NEVER: i64 = -1;
/** The end of the clock. */
const LAST: i64 = 9_223_372_036_854_775_807;

/** The limits of an `LruCache`. */
export interface LruOptions<V> {
  /** How many entries it keeps. It is 10,000 when there is no `maxBytes` either. */
  maxEntries?: i64;
  /** How many bytes its values have together, as `sizeOf` counts them. */
  maxBytes?: i64;
  /** How long a value is good, for those that `set` gives no other time. Without it, they do not expire. */
  ttl?: Duration;
  /** The bytes of a value. */
  sizeOf?: (v: V) => i64;
}

/** What an `LruCache` has counted since it was made. */
export interface LruStats {
  readonly hits: i64;
  readonly misses: i64;
  readonly evictions: i64;
  readonly expirations: i64;
}

class Entry<K, V> {
  readonly key: K;
  readonly value: V;
  readonly bytes: i64;
  /** When it expires, on the clock that never goes back. */
  readonly until: i64;
  newer: Entry<K, V> | null = null;
  older: Entry<K, V> | null = null;

  constructor(key: K, value: V, bytes: i64, until: i64) {
    this.key = key;
    this.value = value;
    this.bytes = bytes;
    this.until = until;
  }
}

/** A value that is loading. */
interface Load<V> {
  readonly number: i64;
  readonly value: Promise<V>;
}

function outOfRange(message: string): Error {
  const error = new RangeError(message);
  error.code = "ERR_OUT_OF_RANGE";
  return error;
}

function atLeastOne(limit: i64 | undefined, name: string): i64 | undefined {
  if (limit !== undefined && limit < 1) {
    throw outOfRange(`\`${name}\` is ${limit}, and the least is 1`);
  }
  return limit;
}

/** When a value of now expires. */
function endOf(ttl: Duration | undefined): i64 {
  if (ttl === undefined) {
    return NEVER;
  }
  if (ttl.totalNanos <= 0) {
    throw outOfRange(`A value cannot last ${ttl}`);
  }
  const now = monotonicNanos();
  return ttl.totalNanos < LAST - now ? now + ttl.totalNanos : NEVER;
}

/**
 * The values that somebody used last. Each core has its own.
 * @example
 * ```ts
 * const names = new LruCache<number, string>({ maxEntries: 100 });
 * names.set(1, "Ada");
 * console.log(names.get(1)); // Ada
 * console.log(names.get(2)); // undefined
 * ```
 */
export class LruCache<K, V> {
  readonly #entries = new HashMap<K, Entry<K, V>>();
  /** The loads that have not ended. */
  readonly #loads = new HashMap<K, Load<V>>();
  #lastLoad: i64 = 0;
  readonly #maxEntries: i64 | undefined;
  readonly #maxBytes: i64 | undefined;
  readonly #ttl: Duration | undefined;
  readonly #sizeOf: ((v: V) => i64) | undefined;
  #newest: Entry<K, V> | null = null;
  #oldest: Entry<K, V> | null = null;
  #bytes: i64 = 0;
  #hits: i64 = 0;
  #misses: i64 = 0;
  #evictions: i64 = 0;
  #expirations: i64 = 0;

  constructor(options: LruOptions<V>) {
    const { maxEntries, maxBytes, ttl, sizeOf } = options;
    if (maxBytes !== undefined && sizeOf === undefined) {
      throw outOfRange("`maxBytes` needs `sizeOf`");
    }
    this.#maxBytes = atLeastOne(maxBytes, "maxBytes");
    this.#maxEntries =
      atLeastOne(maxEntries, "maxEntries") ?? (maxBytes === undefined ? USUAL_ENTRIES : undefined);
    endOf(ttl);
    this.#ttl = ttl;
    this.#sizeOf = sizeOf;
  }

  /** How many entries it has, with those that expired and nobody has asked for since. */
  get size(): i64 {
    return this.#entries.size;
  }

  /** The bytes of its values together, 0 without `sizeOf`. */
  get bytes(): i64 {
    return this.#bytes;
  }

  /** The value of `key`, which becomes the last one that somebody used. */
  get(key: K): V | undefined {
    return this.#read(key)?.value;
  }

  /** The entry of `key`, counted as a hit or as a miss. */
  #read(key: K): Entry<K, V> | null {
    const entry = this.#live(key);
    if (entry === null) {
      this.#misses += 1;
      return null;
    }
    this.#hits += 1;
    if (entry !== this.#newest) {
      this.#unlink(entry);
      this.#link(entry);
    }
    return entry;
  }

  /** The entry of `key` when it has not expired. */
  #live(key: K): Entry<K, V> | null {
    const entry = this.#entries.get(key);
    if (entry === undefined) {
      return null;
    }
    if (entry.until === NEVER || monotonicNanos() < entry.until) {
      return entry;
    }
    this.#remove(entry);
    this.#expirations += 1;
    return null;
  }

  /**
   * Keeps `value` for `ttl`, or for the time of the cache, and takes out the values that nobody has used for longest
   * until it fits. One that is over `maxBytes` alone is not kept.
   */
  set(key: K, value: V, ttl: Duration | undefined = this.#ttl): void {
    const until = endOf(ttl);
    const bytes = this.#sizeOf?.(value) ?? 0;
    if (bytes < 0) {
      throw outOfRange(`\`sizeOf\` gave ${bytes}`);
    }
    this.delete(key);
    if (this.#maxBytes !== undefined && bytes > this.#maxBytes) {
      return;
    }
    const entry = new Entry(key, value, bytes, until);
    this.#entries.set(key, entry);
    this.#bytes += bytes;
    this.#link(entry);
    while (this.#oldest !== null && this.#isOver()) {
      this.#remove(this.#oldest);
      this.#evictions += 1;
    }
  }

  #isOver(): boolean {
    return (this.#maxEntries !== undefined && this.#entries.size > this.#maxEntries) ||
      (this.#maxBytes !== undefined && this.#bytes > this.#maxBytes);
  }

  /** Whether it has a value for `key`. It does not count as a use of the value. */
  has(key: K): boolean {
    return this.#live(key) !== null;
  }

  /** Forgets the value of `key`, and does not keep the one that is loading. Says whether there was a value. */
  delete(key: K): boolean {
    this.#loads.delete(key);
    const isThere = this.#live(key) !== null;
    const entry = this.#entries.get(key);
    if (entry !== undefined) {
      this.#remove(entry);
    }
    return isThere;
  }

  /** Forgets every value, and does not keep the ones that are loading. */
  clear(): void {
    this.#loads.clear();
    this.#entries.clear();
    this.#newest = null;
    this.#oldest = null;
    this.#bytes = 0;
  }

  /**
   * The value of `key`, or the one that `load` gives, which it keeps. The calls that come before `load` ends wait for the
   * same one. When it fails all of them fail, and the next call loads again.
   */
  async getOrLoad(key: K, load: (key: K) => Promise<V>, ttl?: Duration): Promise<V> {
    const entry = this.#read(key);
    if (entry !== null) {
      return entry.value;
    }
    const other = this.#loads.get(key);
    if (other !== undefined) {
      return await other.value;
    }
    this.#lastLoad += 1;
    const number = this.#lastLoad;
    const value = shared(() => this.#loaded(key, load, ttl, number));
    this.#loads.set(key, { number, value });
    return await value;
  }

  async #loaded(
    key: K,
    load: (key: K) => Promise<V>,
    ttl: Duration | undefined,
    number: i64,
  ): Promise<V> {
    try {
      const value = await load(key);
      // A `set`, a `delete` or a `clear` since then says more than this value.
      if (this.#loads.get(key)?.number === number) {
        this.set(key, value, ttl ?? this.#ttl);
      }
      return value;
    } finally {
      if (this.#loads.get(key)?.number === number) {
        this.#loads.delete(key);
      }
    }
  }

  /** What has happened since the cache began. */
  stats(): LruStats {
    return {
      hits: this.#hits,
      misses: this.#misses,
      evictions: this.#evictions,
      expirations: this.#expirations,
    };
  }

  #link(entry: Entry<K, V>): void {
    entry.newer = null;
    entry.older = this.#newest;
    if (this.#newest === null) {
      this.#oldest = entry;
    } else {
      this.#newest.newer = entry;
    }
    this.#newest = entry;
  }

  #unlink({ newer, older }: Entry<K, V>): void {
    if (newer === null) {
      this.#newest = older;
    } else {
      newer.older = older;
    }
    if (older === null) {
      this.#oldest = newer;
    } else {
      older.newer = newer;
    }
  }

  #remove(entry: Entry<K, V>): void {
    this.#entries.delete(entry.key);
    this.#unlink(entry);
    this.#bytes -= entry.bytes;
  }
}
