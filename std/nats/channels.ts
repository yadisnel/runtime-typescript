// The channels of `rt:core` over the subjects of NATS (030 FR-005).
import { type ChannelBackend, subject } from "../core/backend.ts";
import { decode, encode } from "../encoding/msgpack.ts";
import type { NatsClient } from "./client.ts";

/**
 * The channels between the processes that use the server of `client`.
 * @example
 * ```ts
 * import { channel } from "rt:core";
 * async function everywhere(client: NatsClient): Promise<void> {
 *   const news = channel<string>("news", { backend: nats.channels(client) });
 *   await news.publish("hello");
 * }
 * ```
 */
export function channels<T>(client: NatsClient): ChannelBackend<T> {
  return {
    publish: async (channel, message) => {
      client.publish(subject(channel), encode(message));
      await client.flush();
    },
    messages: async function* (channel): AsyncIterable<T> {
      for await (const { data } of client.subscribe(subject(channel))) {
        yield decode<T>(data);
      }
    },
  };
}
