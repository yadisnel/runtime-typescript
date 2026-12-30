// The commands as their parts (037 FR-001), for a client, a pipeline and a transaction.
import type { Bytes } from "../bytes/bytes.ts";
import type { Duration } from "../time/duration.ts";
import type { Arg } from "./calls.ts";
import { RedisError } from "./errors.ts";

export interface SetOptions {
  ex?: Duration;
  nx?: boolean;
  xx?: boolean;
  keepTtl?: boolean;
  get?: boolean;
}

export interface RangeOptions {
  withScores?: boolean;
  rev?: boolean;
  byScore?: boolean;
}

export interface AddOptions {
  maxLen?: i64;
}

export interface ReadOptions {
  count?: i64;
  block?: Duration;
}

export interface ScanOptions {
  match?: string;
  count?: i64;
  type?: string;
}

/** The milliseconds of a time, up to the next one: a time that is not zero never becomes zero. */
function millisOf(time: Duration): string {
  return String(Math.ceil(time.totalMillis()));
}

function flat(pairs: readonly [string, string][]): string[] {
  return pairs.flatMap(([name, value]) => [name, value]);
}

export function set(key: string, value: Arg, options: SetOptions = {}): Arg[] {
  if (options.nx === true && options.xx === true) {
    throw new RedisError("`nx` and `xx` do not go together", "ERR_REDIS_CONFIG", "");
  }
  const command: Arg[] = ["SET", key, value];
  if (options.nx === true) {
    command.push("NX");
  }
  if (options.xx === true) {
    command.push("XX");
  }
  if (options.get === true) {
    command.push("GET");
  }
  if (options.ex !== undefined) {
    command.push("PX", millisOf(options.ex));
  }
  if (options.keepTtl === true) {
    command.push("KEEPTTL");
  }
  return command;
}

export function zrange(key: string, start: i64, stop: i64, options: RangeOptions = {}): Arg[] {
  const command: Arg[] = ["ZRANGE", key, String(start), String(stop)];
  if (options.byScore === true) {
    command.push("BYSCORE");
  }
  if (options.rev === true) {
    command.push("REV");
  }
  if (options.withScores === true) {
    command.push("WITHSCORES");
  }
  return command;
}

export function scan(cursor: string, options: ScanOptions): Arg[] {
  const command: Arg[] = ["SCAN", cursor];
  if (options.match !== undefined) {
    command.push("MATCH", options.match);
  }
  if (options.count !== undefined) {
    command.push("COUNT", String(options.count));
  }
  if (options.type !== undefined) {
    command.push("TYPE", options.type);
  }
  return command;
}

export function xadd(
  key: string,
  id: string,
  fields: [string, string][],
  options: AddOptions = {},
): Arg[] {
  const limit = options.maxLen === undefined ? [] : ["MAXLEN", String(options.maxLen)];
  return ["XADD", key, ...limit, id, ...flat(fields)];
}

/** What a read of streams has after its name: the options, the streams and where to start in each one. */
function reading(streams: [string, string][], options: ReadOptions): string[] {
  const parts: string[] = [];
  if (options.count !== undefined) {
    parts.push("COUNT", String(options.count));
  }
  if (options.block !== undefined) {
    parts.push("BLOCK", millisOf(options.block));
  }
  const names = streams.map(([name]) => name);
  return [...parts, "STREAMS", ...names, ...streams.map(([, id]) => id)];
}

export function xread(streams: [string, string][], options: ReadOptions = {}): Arg[] {
  return ["XREAD", ...reading(streams, options)];
}

export function xreadgroup(
  group: string,
  consumer: string,
  streams: [string, string][],
  options: ReadOptions = {},
): Arg[] {
  return ["XREADGROUP", "GROUP", group, consumer, ...reading(streams, options)];
}

export function get(key: string): Arg[] {
  return ["GET", key];
}

export function getBytes(key: string): Arg[] {
  return ["GET", key];
}

export function del(...keys: string[]): Arg[] {
  return ["DEL", ...keys];
}

export function exists(...keys: string[]): Arg[] {
  return ["EXISTS", ...keys];
}

export function expire(key: string, ttl: Duration): Arg[] {
  return ["PEXPIRE", key, millisOf(ttl)];
}

export function ttl(key: string): Arg[] {
  return ["PTTL", key];
}

export function incr(key: string): Arg[] {
  return ["INCR", key];
}

export function incrBy(key: string, n: i64): Arg[] {
  return ["INCRBY", key, String(n)];
}

export function decr(key: string): Arg[] {
  return ["DECR", key];
}

export function mget(...keys: string[]): Arg[] {
  return ["MGET", ...keys];
}

export function mset(pairs: [string, string][]): Arg[] {
  return ["MSET", ...flat(pairs)];
}

export function hget(key: string, field: string): Arg[] {
  return ["HGET", key, field];
}

export function hset(key: string, fields: [string, string][]): Arg[] {
  return ["HSET", key, ...flat(fields)];
}

export function hgetall(key: string): Arg[] {
  return ["HGETALL", key];
}

export function hdel(key: string, ...fields: string[]): Arg[] {
  return ["HDEL", key, ...fields];
}

export function hincrBy(key: string, field: string, n: i64): Arg[] {
  return ["HINCRBY", key, field, String(n)];
}

export function lpush(key: string, ...values: string[]): Arg[] {
  return ["LPUSH", key, ...values];
}

export function rpush(key: string, ...values: string[]): Arg[] {
  return ["RPUSH", key, ...values];
}

export function lpop(key: string): Arg[] {
  return ["LPOP", key];
}

export function rpop(key: string): Arg[] {
  return ["RPOP", key];
}

export function blpop(keys: string[], timeout: Duration): Arg[] {
  return ["BLPOP", ...keys, String(timeout.totalSeconds())];
}

export function lrange(key: string, start: i64, stop: i64): Arg[] {
  return ["LRANGE", key, String(start), String(stop)];
}

export function llen(key: string): Arg[] {
  return ["LLEN", key];
}

export function sadd(key: string, ...members: string[]): Arg[] {
  return ["SADD", key, ...members];
}

export function srem(key: string, ...members: string[]): Arg[] {
  return ["SREM", key, ...members];
}

export function smembers(key: string): Arg[] {
  return ["SMEMBERS", key];
}

export function sismember(key: string, member: string): Arg[] {
  return ["SISMEMBER", key, member];
}

export function zadd(key: string, members: [f64, string][]): Arg[] {
  return ["ZADD", key, ...members.flatMap(([score, member]) => [String(score), member])];
}

export function zrem(key: string, ...members: string[]): Arg[] {
  return ["ZREM", key, ...members];
}

export function zscore(key: string, member: string): Arg[] {
  return ["ZSCORE", key, member];
}

export function zincrBy(key: string, n: f64, member: string): Arg[] {
  return ["ZINCRBY", key, String(n), member];
}

export function publish(channel: string, message: Arg): Arg[] {
  return ["PUBLISH", channel, message];
}

export function xack(key: string, group: string, ...ids: string[]): Arg[] {
  return ["XACK", key, group, ...ids];
}

export function evaluate(script: string, keys: string[], args: string[]): Arg[] {
  return ["EVAL", script, String(keys.length), ...keys, ...args];
}

export function command(args: (string | Bytes | i64)[]): Arg[] {
  return args.map((arg) => (typeof arg === "number" ? String(arg) : arg));
}
