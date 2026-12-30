// The runs of the jobs between the processes that share a Redis or a Valkey (044 FR-020): `[jobs] leader = "redis"`.
// @internal

import { get as variable } from "../config/env.ts";
import { lead } from "../jobs/leader.ts";
import { i64 } from "../num/convert.ts";
import type { Redis } from "../redis/client.ts";
import { connect } from "../redis/connect.ts";

const PREFIX = "rt:jobs:";
const REVISION = "revision";
const STATE = "state";
/** Writes the state whose last change is the one expected. */
const WRITE = `
if (redis.call('hget', KEYS[1], 'revision') or '0') ~= ARGV[1] then return 0 end
redis.call('hset', KEYS[1], 'state', ARGV[2])
redis.call('hincrby', KEYS[1], 'revision', 1)
return 1`;

let client: Redis | undefined;

function server(): Redis {
  client ??= connect(variable("REDIS_URL"));
  return client;
}

lead({
  read: async (job) => {
    const all = await server().hgetall(PREFIX + job);
    const [revision, state] = [all.get(REVISION), all.get(STATE)];
    return revision === undefined || state === undefined
      ? undefined
      : { state, revision: i64.parse(revision) };
  },
  write: async (job, state, revision) =>
    await server().eval(WRITE, [PREFIX + job], [`${revision}`, state]) === 1,
  record: async (job, place, line) => {
    await server().hset(`${PREFIX}${job}:runs`, [[`${place}`, line]]);
  },
  line: async (job, place) =>
    (await server().hget(`${PREFIX}${job}:runs`, `${place}`)) ?? undefined,
});
