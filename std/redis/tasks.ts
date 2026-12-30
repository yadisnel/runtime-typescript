// The runs of a task in Redis or Valkey (044 FR-010). `:due` has the time at which each run may be taken. Who takes one
// moves its time a lease ahead, so that the run comes back if nobody says that it ended.
import { LEASE, type TakenRun, type TaskStore } from "../http/task_store.ts";
import { i32 as toI32 } from "../num/convert.ts";
import { Duration } from "../time/duration.ts";
import { pause } from "../timer/pause.ts";
import type { Redis, RedisScript } from "./client.ts";
import { texts } from "./replies.ts";

/** The longest wait before the server is asked whether another process has added runs. */
const LOOK = 1000;
const PARTS = 3;

const NOW = `
local time = redis.call('time')
local now = time[1] * 1000 + math.floor(time[2] / 1000)
local function at(wait) return string.format('%.0f', now + wait) end`;

/** The data, the wait and, when there is one, the key. A run with a key is not added while another one waits. */
const ADD = `${NOW}
if ARGV[3] and redis.call('hexists', KEYS[4], ARGV[3]) == 1 then return 0 end
local id = string.format('%016.0f', redis.call('incr', KEYS[6]))
redis.call('hset', KEYS[2], id, ARGV[1])
if ARGV[3] then
  redis.call('hset', KEYS[4], ARGV[3], id)
  redis.call('hset', KEYS[5], id, ARGV[3])
end
redis.call('zadd', KEYS[1], at(ARGV[2]), id)
return 1`;

/** The most runs and the lease. Gives the wait until the next run, and the id, the attempt and the data of each one. */
const TAKE = `${NOW}
local ids = redis.call('zrangebyscore', KEYS[1], '-inf', at(0), 'limit', 0, ARGV[1])
local out = {'0'}
for _, id in ipairs(ids) do
  redis.call('zadd', KEYS[1], at(ARGV[2]), id)
  local key = redis.call('hget', KEYS[5], id)
  if key then
    redis.call('hdel', KEYS[4], key)
    redis.call('hdel', KEYS[5], id)
  end
  out[#out + 1] = id
  out[#out + 1] = tostring(redis.call('hincrby', KEYS[3], id, 1))
  out[#out + 1] = redis.call('hget', KEYS[2], id)
end
if #ids == 0 then
  local first = redis.call('zrange', KEYS[1], 0, 0, 'withscores')
  out[1] = first[2] and string.format('%.0f', math.max(first[2] - now, 0)) or '-1'
end
return out`;

/** The id, the attempt and the wait: the run may be taken after it, unless another process has taken it already. */
const MOVE = `${NOW}
if redis.call('hget', KEYS[3], ARGV[1]) ~= ARGV[2] then return 0 end
return redis.call('zadd', KEYS[1], 'xx', 'ch', at(ARGV[3]), ARGV[1])`;

/** The id and the attempt. */
const END = `
if redis.call('hget', KEYS[3], ARGV[1]) ~= ARGV[2] then return 0 end
redis.call('hdel', KEYS[2], ARGV[1])
redis.call('hdel', KEYS[3], ARGV[1])
return redis.call('zrem', KEYS[1], ARGV[1])`;

function millisOf(time: Duration): string {
  return `${Math.ceil(time.totalMillis())}`;
}

export class RedisTasks implements TaskStore {
  /** Between braces, so that a cluster has them all in one server. */
  readonly #keys: string[];
  readonly #add: RedisScript;
  readonly #take: RedisScript;
  readonly #move: RedisScript;
  readonly #end: RedisScript;
  /** Ends the wait of `take` when this core adds a run. */
  #wait = new AbortController();

  constructor(client: Redis, name: string) {
    this.#keys = ["due", "data", "attempts", "keys", "key-of", "last"].map(
      (part) => `rt:task:{${name}}:${part}`,
    );
    this.#add = client.script(ADD);
    this.#take = client.script(TAKE);
    this.#move = client.script(MOVE);
    this.#end = client.script(END);
  }

  async add(data: string, delay: Duration, key: string | undefined): Promise<void> {
    const args = [data, millisOf(delay)];
    await this.#add.run(this.#keys, key === undefined ? args : [...args, key]);
    this.#wait.abort();
  }

  async *take(count: i32): AsyncIterable<TakenRun> {
    const waiting = new AbortController();
    this.#wait = waiting;
    const [wait = "", ...found] = texts(
      await this.#take.run(this.#keys, [`${count}`, millisOf(LEASE)]),
    );
    for (let at = 0; at + PARTS <= found.length; at += PARTS) {
      const [id = "", attempt = "", data = ""] = found.slice(at, at + PARTS);
      yield this.#taken(id, attempt, data);
    }
    if (found.length === 0) {
      const next = Number(wait);
      const millis = next < 0 ? LOOK : Math.min(next, LOOK);
      await pause(Duration.millis(millis), waiting.signal);
    }
  }

  #taken(id: string, attempt: string, data: string): TakenRun {
    const move = async (wait: Duration): Promise<void> => {
      await this.#move.run(this.#keys, [id, attempt, millisOf(wait)]);
    };
    return {
      data,
      attempt: toI32(Number(attempt)),
      keep: () => move(LEASE),
      again: move,
      end: async () => {
        await this.#end.run(this.#keys, [id, attempt]);
      },
    };
  }
}
