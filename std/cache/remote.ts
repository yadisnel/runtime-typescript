// `cache.redis` (037 FR-004): values that the processes share in Redis or Valkey.
import type { Bytes } from "../bytes/bytes.ts";
import { decode, encode } from "../encoding/msgpack.ts";
import type { Redis } from "../redis/client.ts";
import { Duration } from "../time/duration.ts";
import { LruCache } from "./lru.ts";

/** The prefix of the keys of a cache in Redis, and how long a value lasts there. */
export interface RemoteOptions {
  /** What the keys start with in the server. */
  prefix: string;
  ttl: Duration;
}

/** How long a core gives again what `getOrLoad` has just found, without asking the server. */
const NEAR = Duration.seconds(1);
const NEAR_ENTRIES: i64 = 1024;

interface Found<V> {
  readonly value: V;
}

/** The value of `data`; none for one that another version of the program wrote with another type. */
function valueOf<V>(data: Bytes): Found<V> | undefined {
  try {
    return { value: decode<V>(data) };
  } catch {
    return undefined;
  }
}

/**
 * A cache in Redis that every server shares, with the most used values also in memory.
 * @example
 * ```ts
 * import type { Redis } from "rt:redis";
 * import { Duration } from "rt:time";
 * async function forget(client: Redis, id: number): Promise<void> {
 *   const names = new RemoteCache<string>(client, { prefix: "name:", ttl: Duration.minutes(5) });
 *   await names.delete(String(id));
 * }
 * ```
 */
export class RemoteCache<V> {
  readonly #client: Redis;
  readonly #prefix: string;
  readonly #ttl: Duration;
  readonly #near = new LruCache<string, V>({ maxEntries: NEAR_ENTRIES, ttl: NEAR });

  constructor(client: Redis, { prefix, ttl }: RemoteOptions) {
    this.#client = client;
    this.#prefix = prefix;
    this.#ttl = ttl;
  }

  async #found(key: string): Promise<Found<V> | undefined> {
    const data = await this.#client.getBytes(this.#prefix + key);
    return data === null ? undefined : valueOf<V>(data);
  }

  async get(key: string): Promise<V | undefined> {
    return (await this.#found(key))?.value;
  }

  async set(key: string, value: V, ttl: Duration = this.#ttl): Promise<void> {
    this.#near.delete(key);
    await this.#client.set(this.#prefix + key, encode(value), { ex: ttl });
    // Somebody may have asked for the old one meanwhile.
    this.#near.delete(key);
  }

  async delete(key: string): Promise<void> {
    this.#near.delete(key);
    await this.#client.del(this.#prefix + key);
    this.#near.delete(key);
  }

  /** The value of `key`, or the one that `load` gives. The calls of a core that come together wait for one answer. */
  async getOrLoad(key: string, load: () => Promise<V>, ttl: Duration = this.#ttl): Promise<V> {
    const near = ttl.compare(NEAR) < 0 ? ttl : NEAR;
    return await this.#near.getOrLoad(
      key,
      async () => {
        const found = await this.#found(key);
        if (found !== undefined) {
          return found.value;
        }
        const value = await load();
        await this.#client.set(this.#prefix + key, encode(value), { ex: ttl });
        return value;
      },
      near,
    );
  }
}

/**
 * A cache in the server of `client`, for all the processes that use it with the same prefix.
 * @example
 * ```ts
 * import type { Redis } from "rt:redis";
 * import { Duration } from "rt:time";
 * async function userName(client: Redis, id: number): Promise<string> {
 *   const names = cache.redis<string>(client, { prefix: "name:", ttl: Duration.minutes(5) });
 *   return await names.getOrLoad(String(id), async () => "Ada");
 * }
 * ```
 */
export function redis<V>(client: Redis, options: RemoteOptions): RemoteCache<V> {
  return new RemoteCache<V>(client, options);
}
