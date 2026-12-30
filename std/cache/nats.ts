// The tags of `rt:cache` between the processes that share a server of NATS (066 FR-004): `[cache] backend = "nats"`.
// @internal

import { channels } from "../nats/channels.ts";
import { usualServer } from "../nats/usual.ts";
import { type Change, join } from "./peers.ts";

join({
  publish: async (channel, message) => {
    await channels<Change>(await usualServer()).publish(channel, message);
  },
  messages: async function* (channel): AsyncIterable<Change> {
    yield* channels<Change>(await usualServer()).messages(channel);
  },
});
