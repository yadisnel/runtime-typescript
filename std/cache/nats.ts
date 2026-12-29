// The tags of `rt:cache` between the processes that share a server of NATS (066 FR-004): `[cache] backend = "nats"`.
import { get as variable } from "../config/env.ts";
import type { ChannelBackend } from "../core/backend.ts";
import { channels, connect } from "../nats/connect.ts";
import { type Change, join } from "./peers.ts";

const DEFAULT_URL = "nats://127.0.0.1:4222";

let joined: Promise<ChannelBackend<Change>> | undefined;

async function connected(): Promise<ChannelBackend<Change>> {
  return channels<Change>(await connect((variable("NATS_URL") ?? DEFAULT_URL).split(",")));
}

/** The server of this core. One that did not answer is tried again the next time. */
async function server(): Promise<ChannelBackend<Change>> {
  joined ??= connected();
  try {
    return await joined;
  } catch (error) {
    joined = undefined;
    throw error;
  }
}

join({
  publish: async (channel, message) => await (await server()).publish(channel, message),
  messages: async function* (channel): AsyncIterable<Change> {
    yield* (await server()).messages(channel);
  },
});
