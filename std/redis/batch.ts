// `pipeline` and `multi` (037 FR-001): commands that go together.
import type { Bytes } from "../bytes/bytes.ts";
import type { Duration } from "../time/duration.ts";
import type { Arg, RespValue } from "./calls.ts";
import * as commands from "./commands.ts";
import type { AddOptions, RangeOptions, ReadOptions, SetOptions } from "./commands.ts";
import { list } from "./replies.ts";

/** Runs the commands together and gives the reply of all of them. */
type Runs = (commands: Arg[][]) => Promise<RespValue>;

/** Commands that wait for `exec`. */
abstract class Batch {
  #commands: Arg[][] = [];

  #add(command: Arg[]): this {
    this.#commands.push(command);
    return this;
  }

  /** The commands, which leave the batch empty for others. */
  protected taken(): Arg[][] {
    const taken = this.#commands;
    this.#commands = [];
    return taken;
  }

  command(args: (string | Bytes | i64)[]): this {
    return this.#add(commands.command(args));
  }

  get(key: string): this {
    return this.#add(commands.get(key));
  }

  set(key: string, value: Arg, options: SetOptions = {}): this {
    return this.#add(commands.set(key, value, options));
  }

  del(...keys: string[]): this {
    return this.#add(commands.del(...keys));
  }

  exists(...keys: string[]): this {
    return this.#add(commands.exists(...keys));
  }

  expire(key: string, ttl: Duration): this {
    return this.#add(commands.expire(key, ttl));
  }

  ttl(key: string): this {
    return this.#add(commands.ttl(key));
  }

  incr(key: string): this {
    return this.#add(commands.incr(key));
  }

  incrBy(key: string, n: i64): this {
    return this.#add(commands.incrBy(key, n));
  }

  decr(key: string): this {
    return this.#add(commands.decr(key));
  }

  mget(...keys: string[]): this {
    return this.#add(commands.mget(...keys));
  }

  mset(pairs: [string, string][]): this {
    return this.#add(commands.mset(pairs));
  }

  hget(key: string, field: string): this {
    return this.#add(commands.hget(key, field));
  }

  hset(key: string, fields: [string, string][]): this {
    return this.#add(commands.hset(key, fields));
  }

  hgetall(key: string): this {
    return this.#add(commands.hgetall(key));
  }

  hdel(key: string, ...fields: string[]): this {
    return this.#add(commands.hdel(key, ...fields));
  }

  hincrBy(key: string, field: string, n: i64): this {
    return this.#add(commands.hincrBy(key, field, n));
  }

  lpush(key: string, ...values: string[]): this {
    return this.#add(commands.lpush(key, ...values));
  }

  rpush(key: string, ...values: string[]): this {
    return this.#add(commands.rpush(key, ...values));
  }

  lpop(key: string): this {
    return this.#add(commands.lpop(key));
  }

  rpop(key: string): this {
    return this.#add(commands.rpop(key));
  }

  blpop(keys: string[], timeout: Duration): this {
    return this.#add(commands.blpop(keys, timeout));
  }

  lrange(key: string, start: i64, stop: i64): this {
    return this.#add(commands.lrange(key, start, stop));
  }

  llen(key: string): this {
    return this.#add(commands.llen(key));
  }

  sadd(key: string, ...members: string[]): this {
    return this.#add(commands.sadd(key, ...members));
  }

  srem(key: string, ...members: string[]): this {
    return this.#add(commands.srem(key, ...members));
  }

  smembers(key: string): this {
    return this.#add(commands.smembers(key));
  }

  sismember(key: string, member: string): this {
    return this.#add(commands.sismember(key, member));
  }

  zadd(key: string, members: [f64, string][]): this {
    return this.#add(commands.zadd(key, members));
  }

  zrange(key: string, start: i64, stop: i64, options: RangeOptions = {}): this {
    return this.#add(commands.zrange(key, start, stop, options));
  }

  zrem(key: string, ...members: string[]): this {
    return this.#add(commands.zrem(key, ...members));
  }

  zscore(key: string, member: string): this {
    return this.#add(commands.zscore(key, member));
  }

  zincrBy(key: string, n: f64, member: string): this {
    return this.#add(commands.zincrBy(key, n, member));
  }

  publish(channel: string, message: Arg): this {
    return this.#add(commands.publish(channel, message));
  }

  xadd(key: string, id: string, fields: [string, string][], options: AddOptions = {}): this {
    return this.#add(commands.xadd(key, id, fields, options));
  }

  xread(streams: [string, string][], options: ReadOptions = {}): this {
    return this.#add(commands.xread(streams, options));
  }

  xreadgroup(
    group: string,
    consumer: string,
    streams: [string, string][],
    options: ReadOptions = {},
  ): this {
    return this.#add(commands.xreadgroup(group, consumer, streams, options));
  }

  xack(key: string, group: string, ...ids: string[]): this {
    return this.#add(commands.xack(key, group, ...ids));
  }

  eval(script: string, keys: string[], args: string[]): this {
    return this.#add(commands.evaluate(script, keys, args));
  }
}

/**
 * Commands that go in one write.
 * @example
 * ```ts
 * async function visit(client: Redis): Promise<number> {
 *   const commands = client.pipeline();
 *   commands.incr("visits");
 *   commands.incr("visits:today");
 *   return (await commands.exec()).length;
 * }
 * ```
 */
export class RedisPipeline extends Batch {
  readonly #run: Runs;

  constructor(run: Runs) {
    super();
    this.#run = run;
  }

  /** Runs the commands and gives their replies in order. The one of a command that failed is its error. */
  async exec(): Promise<RespValue[]> {
    const taken = this.taken();
    return taken.length === 0 ? [] : list(await this.#run(taken));
  }
}

/**
 * Commands that the server runs with no other between them.
 * @example
 * ```ts
 * async function take(client: Redis): Promise<boolean> {
 *   const commands = client.multi();
 *   commands.decr("stock");
 *   commands.incr("sold");
 *   return (await commands.exec()) !== null;
 * }
 * ```
 */
export class RedisTransaction extends Batch {
  readonly #run: Runs;

  constructor(run: Runs) {
    super();
    this.#run = run;
  }

  /** Runs the commands and gives their replies in order, or `null` when a key that was watched changed. */
  async exec(): Promise<RespValue[] | null> {
    const reply = await this.#run(this.taken());
    return reply === null ? null : list(reply);
  }
}
