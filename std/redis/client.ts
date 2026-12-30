// The client of `rt:redis` (037 FR-001, FR-002).
import type { RecordStore } from "../auth/records.ts";
import type { Bytes } from "../bytes/bytes.ts";
import type { HashMap } from "../collections/structures/hashmap.ts";
import type { TaskStore } from "../http/task_store.ts";
import type { Duration } from "../time/duration.ts";
import { RedisPipeline, RedisTransaction } from "./batch.ts";
import {
  type Arg,
  answered,
  answeredNow,
  CLOSE,
  HOLD,
  NEW,
  ONE,
  putCommands,
  RELEASE,
  type RespValue,
  redisCall,
  RUN,
  SCRIPT,
  SEVERAL,
  TRANSACTION,
  valueOf,
} from "./calls.ts";
import * as commands from "./commands.ts";
import type { AddOptions, RangeOptions, ReadOptions, ScanOptions, SetOptions } from "./commands.ts";
import { observed } from "./observed.ts";
import { type ConnectOptions, putOptions } from "./options.ts";
import { RedisRecords } from "./records.ts";
import * as replies from "./replies.ts";
import type { StreamEntries } from "./replies.ts";
import { heard, heardByPattern, heardData } from "./subscriptions.ts";
import { RedisTasks } from "./tasks.ts";

const DEFAULT_URL = "redis://127.0.0.1:6379";

/**
 * A script that the server keeps after its first run.
 * @example
 * ```ts
 * async function next(client: Redis): Promise<void> {
 *   const step = client.script("return redis.call('incr', KEYS[1])");
 *   await step.run(["turn"], []);
 * }
 * ```
 */
export class RedisScript {
  readonly #run: (keys: string[], args: string[]) => Promise<RespValue>;

  constructor(run: (keys: string[], args: string[]) => Promise<RespValue>) {
    this.#run = run;
  }

  async run(keys: string[], args: string[]): Promise<RespValue> {
    return await this.#run(keys, args);
  }
}

/**
 * A client, whose connections are of its core.
 * @example
 * ```ts
 * import { Duration } from "rt:time";
 * async function remember(client: Redis, name: string): Promise<string | null> {
 *   await client.set("name", name, { ex: Duration.minutes(5) });
 *   return await client.get("name");
 * }
 * ```
 */
export class Redis {
  readonly #client: i64;
  /** The connection that `watch` took, or 0. */
  readonly #held: i64;

  constructor(client: i64, held: i64) {
    this.#client = client;
    this.#held = held;
  }

  async #run(how: i64, all: Arg[][], asBytes: boolean = false): Promise<RespValue> {
    return await observed(how, all, async () => {
      const call = redisCall(RUN).number(this.#client).number(this.#held).flag(asBytes).number(how);
      return valueOf(await answered(putCommands(call, all)));
    });
  }

  async #one(command: Arg[]): Promise<RespValue> {
    return await this.#run(ONE, [command]);
  }

  async get(key: string): Promise<string | null> {
    return replies.textOrNull(await this.#one(commands.get(key)));
  }

  async getBytes(key: string): Promise<Bytes | null> {
    return replies.bytesOrNull(await this.#run(ONE, [commands.get(key)], true));
  }

  async set(key: string, value: Arg, options: SetOptions = {}): Promise<string | null> {
    return replies.textOrNull(await this.#one(commands.set(key, value, options)));
  }

  async del(...keys: string[]): Promise<i64> {
    return replies.integer(await this.#one(commands.del(...keys)));
  }

  async exists(...keys: string[]): Promise<i64> {
    return replies.integer(await this.#one(commands.exists(...keys)));
  }

  async expire(key: string, ttl: Duration): Promise<boolean> {
    return replies.flag(await this.#one(commands.expire(key, ttl)));
  }

  async ttl(key: string): Promise<Duration | null> {
    return replies.timeLeft(await this.#one(commands.ttl(key)));
  }

  async incr(key: string): Promise<i64> {
    return replies.integer(await this.#one(commands.incr(key)));
  }

  async incrBy(key: string, n: i64): Promise<i64> {
    return replies.integer(await this.#one(commands.incrBy(key, n)));
  }

  async decr(key: string): Promise<i64> {
    return replies.integer(await this.#one(commands.decr(key)));
  }

  async mget(...keys: string[]): Promise<(string | null)[]> {
    return replies.textsOrNull(await this.#one(commands.mget(...keys)));
  }

  async mset(pairs: [string, string][]): Promise<void> {
    await this.#one(commands.mset(pairs));
  }

  async hget(key: string, field: string): Promise<string | null> {
    return replies.textOrNull(await this.#one(commands.hget(key, field)));
  }

  async hset(key: string, fields: [string, string][]): Promise<i64> {
    return replies.integer(await this.#one(commands.hset(key, fields)));
  }

  async hgetall(key: string): Promise<HashMap<string, string>> {
    return replies.hash(await this.#one(commands.hgetall(key)));
  }

  async hdel(key: string, ...fields: string[]): Promise<i64> {
    return replies.integer(await this.#one(commands.hdel(key, ...fields)));
  }

  async hincrBy(key: string, field: string, n: i64): Promise<i64> {
    return replies.integer(await this.#one(commands.hincrBy(key, field, n)));
  }

  async lpush(key: string, ...values: string[]): Promise<i64> {
    return replies.integer(await this.#one(commands.lpush(key, ...values)));
  }

  async rpush(key: string, ...values: string[]): Promise<i64> {
    return replies.integer(await this.#one(commands.rpush(key, ...values)));
  }

  async lpop(key: string): Promise<string | null> {
    return replies.textOrNull(await this.#one(commands.lpop(key)));
  }

  async rpop(key: string): Promise<string | null> {
    return replies.textOrNull(await this.#one(commands.rpop(key)));
  }

  async blpop(keys: string[], timeout: Duration): Promise<[string, string] | null> {
    return replies.firstOf(await this.#one(commands.blpop(keys, timeout)));
  }

  async lrange(key: string, start: i64, stop: i64): Promise<string[]> {
    return replies.texts(await this.#one(commands.lrange(key, start, stop)));
  }

  async llen(key: string): Promise<i64> {
    return replies.integer(await this.#one(commands.llen(key)));
  }

  async sadd(key: string, ...members: string[]): Promise<i64> {
    return replies.integer(await this.#one(commands.sadd(key, ...members)));
  }

  async srem(key: string, ...members: string[]): Promise<i64> {
    return replies.integer(await this.#one(commands.srem(key, ...members)));
  }

  async smembers(key: string): Promise<string[]> {
    return replies.texts(await this.#one(commands.smembers(key)));
  }

  async sismember(key: string, member: string): Promise<boolean> {
    return replies.flag(await this.#one(commands.sismember(key, member)));
  }

  async zadd(key: string, members: [f64, string][]): Promise<i64> {
    return replies.integer(await this.#one(commands.zadd(key, members)));
  }

  async zrange(
    key: string,
    start: i64,
    stop: i64,
    options?: { withScores?: false; rev?: boolean; byScore?: boolean },
  ): Promise<string[]>;
  async zrange(
    key: string,
    start: i64,
    stop: i64,
    options: { withScores: true; rev?: boolean; byScore?: boolean },
  ): Promise<[string, f64][]>;
  async zrange(key: string, start: i64, stop: i64, options: RangeOptions = {}): Promise<
    string[] | [string, f64][]
  > {
    const reply = await this.#one(commands.zrange(key, start, stop, options));
    return options.withScores === true ? replies.scored(reply) : replies.texts(reply);
  }

  async zrem(key: string, ...members: string[]): Promise<i64> {
    return replies.integer(await this.#one(commands.zrem(key, ...members)));
  }

  async zscore(key: string, member: string): Promise<f64 | null> {
    return replies.doubleOrNull(await this.#one(commands.zscore(key, member)));
  }

  async zincrBy(key: string, n: f64, member: string): Promise<f64> {
    return replies.double(await this.#one(commands.zincrBy(key, n, member)));
  }

  async publish(channel: string, message: Arg): Promise<i64> {
    return replies.integer(await this.#one(commands.publish(channel, message)));
  }

  async xadd(
    key: string,
    id: string,
    fields: [string, string][],
    options: AddOptions = {},
  ): Promise<string> {
    return replies.text(await this.#one(commands.xadd(key, id, fields, options)));
  }

  async xread(streams: [string, string][], options: ReadOptions = {}): Promise<StreamEntries> {
    return replies.streams(await this.#one(commands.xread(streams, options)));
  }

  async xreadgroup(
    group: string,
    consumer: string,
    streams: [string, string][],
    options: ReadOptions = {},
  ): Promise<StreamEntries> {
    return replies.streams(await this.#one(commands.xreadgroup(group, consumer, streams, options)));
  }

  async xack(key: string, group: string, ...ids: string[]): Promise<i64> {
    return replies.integer(await this.#one(commands.xack(key, group, ...ids)));
  }

  async eval(script: string, keys: string[], args: string[]): Promise<RespValue> {
    return await this.#one(commands.evaluate(script, keys, args));
  }

  /** The keys of the server. One that changes during the search can come twice. */
  async *scan(options: ScanOptions = {}): AsyncIterable<string> {
    let cursor = "0";
    do {
      const found = replies.page(await this.#one(commands.scan(cursor, options)));
      yield* found.keys;
      cursor = found.cursor;
    } while (cursor !== "0");
  }

  subscribe(...channels: string[]): AsyncIterable<{ channel: string; message: string }> {
    return heard(this.#client, channels);
  }

  psubscribe(...patterns: string[]): AsyncIterable<
    { channel: string; pattern: string; message: string }
  > {
    return heardByPattern(this.#client, patterns);
  }

  data$(channel: string): AsyncIterable<Bytes> {
    return heardData(this.#client, channel);
  }

  tasks$(name: string): TaskStore {
    return new RedisTasks(this, name);
  }

  records$(use: string): RecordStore {
    return new RedisRecords(this, use);
  }

  script(source: string): RedisScript {
    return new RedisScript((keys, args) =>
      this.#run(SCRIPT, [commands.evaluate(source, keys, args)]));
  }

  pipeline(): RedisPipeline {
    return new RedisPipeline((all) => this.#run(SEVERAL, all));
  }

  multi(): RedisTransaction {
    return new RedisTransaction((all) => this.#run(TRANSACTION, all));
  }

  /** A client on a connection of its own that watches the keys. `close` ends it. */
  async watch(...keys: string[]): Promise<Redis> {
    const call = redisCall(HOLD).number(this.#client);
    for (const key of keys) {
      call.text(key);
    }
    await answered(call);
    const held = call.numberAt(0);
    call.end();
    return new Redis(this.#client, held);
  }

  async command(args: (string | Bytes | i64)[]): Promise<RespValue> {
    return await this.#one(commands.command(args));
  }

  async ping(): Promise<string> {
    return replies.text(await this.#one(["PING"]));
  }

  async close(): Promise<void> {
    const call = this.#held === 0
      ? redisCall(CLOSE).number(this.#client)
      : redisCall(RELEASE).number(this.#held);
    answeredNow(call).end();
  }

  async [Symbol.asyncDispose](): Promise<void> {
    await this.close();
  }
}

/**
 * A client of a server. It connects when a command needs it.
 * @example
 * ```ts
 * async function ping(): Promise<string> {
 *   await using client = redis.connect("redis://localhost:6379");
 *   return await client.ping();
 * }
 * ```
 */
export function connect(url: string = DEFAULT_URL, options: ConnectOptions = {}): Redis {
  const call = answeredNow(putOptions(redisCall(NEW), url, options));
  const client = call.numberAt(0);
  call.end();
  return new Redis(client, 0);
}
