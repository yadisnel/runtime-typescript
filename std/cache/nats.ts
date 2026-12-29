// The tags of `rt:cache` between the processes that share a server of NATS (066 FR-004): `[cache] backend = "nats"`.
import { get as variable } from "../config/env.ts";
import { nats, type NatsClient } from "../nats/mod.ts";
import { CHANNEL, join } from "./peers.ts";

const DEFAULT_URL = "nats://127.0.0.1:4222";

let joined: Promise<NatsClient> | undefined;

/** The client of this core. One that could not connect is tried again the next time. */
async function client(): Promise<NatsClient> {
  joined ??= nats.connect((variable("NATS_URL") ?? DEFAULT_URL).split(","));
  try {
    return await joined;
  } catch (error) {
    joined = undefined;
    throw error;
  }
}

async function* messages(from: NatsClient): AsyncIterable<string> {
  for await (const { data } of from.subscribe(CHANNEL)) {
    yield data.toText();
  }
}

join(
  async (text) => {
    const to = await client();
    to.publish(CHANNEL, text);
    await to.flush();
  },
  async () => messages(await client()),
);
