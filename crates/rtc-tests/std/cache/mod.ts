// The exports of `rt:cache` as its contracts declare them, for the programs of the suites until `std/cache` exists.

import type { Ctx } from "rt:http";
import type { Duration } from "rt:time";
import type { Component } from "rt:ui";

export declare function cached<A extends Sendable[], R extends Serializable>(
  f: (...args: A) => Promise<R> | R,
  options?: {
    life?: CacheLife;
    tags?: string[] | ((...args: A) => string[]);
    key?: (...args: A) => string;
  },
): (...args: A) => Promise<R>;

export declare function cachedComponent<P extends Serializable>(
  component: Component<P>,
  options?: { life?: CacheLife; tags?: string[] | ((props: P) => string[]) },
): Component<P>;

export type CacheLife =
  | "seconds"
  | "minutes"
  | "hours"
  | "days"
  | "weeks"
  | "max"
  | { stale?: Duration; revalidate?: Duration; expire?: Duration };

export declare function cacheTag(...tags: string[]): void;

export declare function revalidateTag(tag: string, profile?: CacheLife): Promise<void>;

export declare function updateTag(tag: string): Promise<void>;

export declare function revalidatePath(path: string, kind?: "page" | "layout"): Promise<void>;

export declare function connection(): Promise<void>;

export declare function draftMode(ctx: Ctx): {
  isEnabled: boolean;
  enable(): void;
  disable(): void;
};

export declare class LruCache<K, V> {
  constructor(
    options: { maxEntries?: i64; maxBytes?: i64; ttl?: Duration; sizeOf?: (v: V) => i64 },
  );
  get(key: K): V | undefined;
  set(key: K, value: V, ttl?: Duration): void;
  has(key: K): boolean;
  delete(key: K): boolean;
  clear(): void;
  readonly size: i64;
  readonly bytes: i64;
  getOrLoad(key: K, load: (key: K) => Promise<V>, ttl?: Duration): Promise<V>;
  stats(): { hits: i64; misses: i64; evictions: i64; expirations: i64 };
}

export declare class RemoteCache<V> {
  get(key: string): Promise<V | undefined>;
  set(key: string, value: V, ttl?: Duration): Promise<void>;
  delete(key: string): Promise<void>;
  getOrLoad(key: string, load: () => Promise<V>, ttl?: Duration): Promise<V>;
}

export declare const cache: {
  local<K, V>(name: string, options: LruOptions<V>): () => LruCache<K, V>;
  memo<A extends unknown[], R, K = A>(
    f: (...args: A) => Promise<R>,
    options: { ttl: Duration; maxEntries?: i64; key?: (...args: A) => K },
  ): (...args: A) => Promise<R>;
  redis<V>(client: Redis, options: { prefix: string; ttl: Duration }): RemoteCache<V>;
};

// What the contracts name and do not declare.

export interface LruOptions<V> {
  maxEntries?: i64;
  maxBytes?: i64;
  ttl?: Duration;
  sizeOf?: (v: V) => i64;
}
interface Redis {
  ping(): Promise<string>;
}
type Sendable = unknown;
type Serializable = unknown;
