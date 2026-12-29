// The tags of `rt:cache` between the processes that share a Redis or a Valkey (066 FR-004): `[cache] backend = "redis"`.
import { get as variable } from "../config/env.ts";
import { redis } from "../redis/mod.ts";
import { CHANNEL, join } from "./peers.ts";

const client = redis.connect(variable("REDIS_URL"));

async function* messages(): AsyncIterable<string> {
  for await (const { message } of client.subscribe(CHANNEL)) {
    yield message;
  }
}

join(
  async (text) => {
    await client.publish(CHANNEL, text);
  },
  async () => messages(),
);
