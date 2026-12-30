// The channels of `rt:core` over the publications of Redis and Valkey (030 FR-005).
import { type ChannelBackend, subject } from "../core/backend.ts";
import { decode, encode } from "../encoding/msgpack.ts";
import type { Redis } from "./client.ts";

/**
 * The channels between the processes that use the server of `client`.
 * @example
 * ```ts
 * import { channel } from "rt:core";
 * async function everywhere(client: Redis): Promise<void> {
 *   const news = channel<string>("news", { backend: redis.channels(client) });
 *   await news.publish("hello");
 * }
 * ```
 */
export function channels<T>(client: Redis): ChannelBackend<T> {
  return {
    publish: async (channel, message) => {
      await client.publish(subject(channel), encode(message));
    },
    messages: async function* (channel): AsyncIterable<T> {
      for await (const data of client.data$(subject(channel))) {
        yield decode<T>(data);
      }
    },
  };
}
