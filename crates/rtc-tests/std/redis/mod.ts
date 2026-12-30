// The exports of `rt:redis` as its contracts declare them, for the programs of the suites until `std/redis` exists.

import type { Bytes } from "rt:bytes";
import type { HashMap } from "rt:collections";
import type { ChannelBackend } from "rt:core";
import type { TlsClientOptions } from "rt:net";
import type { Duration } from "rt:time";

export declare class RedisError extends Error { code: string; serverMessage: string }

export declare class Redis {
  get(key: string): Promise<string | null>;
  getBytes(key: string): Promise<Bytes | null>;
  set(key: string, value: string | Bytes, options?: { ex?: Duration; nx?: boolean; xx?: boolean; keepTtl?: boolean; get?: boolean }): Promise<string | null>;
  del(...keys: string[]): Promise<i64>;
  exists(...keys: string[]): Promise<i64>;
  expire(key: string, ttl: Duration): Promise<boolean>;
  ttl(key: string): Promise<Duration | null>;
  incr(key: string): Promise<i64>;
  incrBy(key: string, n: i64): Promise<i64>;
  decr(key: string): Promise<i64>;
  mget(...keys: string[]): Promise<(string | null)[]>;
  mset(pairs: [string, string][]): Promise<void>;
  hget(key: string, field: string): Promise<string | null>;
  hset(key: string, fields: [string, string][]): Promise<i64>;
  hgetall(key: string): Promise<HashMap<string, string>>;
  hdel(key: string, ...fields: string[]): Promise<i64>;
  hincrBy(key: string, field: string, n: i64): Promise<i64>;
  lpush(key: string, ...values: string[]): Promise<i64>;
  rpush(key: string, ...values: string[]): Promise<i64>;
  lpop(key: string): Promise<string | null>;
  rpop(key: string): Promise<string | null>;
  blpop(keys: string[], timeout: Duration): Promise<[string, string] | null>;
  lrange(key: string, start: i64, stop: i64): Promise<string[]>;
  llen(key: string): Promise<i64>;
  sadd(key: string, ...members: string[]): Promise<i64>;
  srem(key: string, ...members: string[]): Promise<i64>;
  smembers(key: string): Promise<string[]>;
  sismember(key: string, member: string): Promise<boolean>;
  zadd(key: string, members: [f64, string][]): Promise<i64>;
  zrange(key: string, start: i64, stop: i64, options?: { withScores?: boolean; rev?: boolean; byScore?: boolean }): Promise<string[] | [string, f64][]>;
  zrem(key: string, ...members: string[]): Promise<i64>;
  zscore(key: string, member: string): Promise<f64 | null>;
  zincrBy(key: string, n: f64, member: string): Promise<f64>;
  scan(options?: { match?: string; count?: i64; type?: string }): AsyncIterable<string>;
  publish(channel: string, message: string | Bytes): Promise<i64>;
  subscribe(...channels: string[]): AsyncIterable<{ channel: string; message: string }>;
  psubscribe(...patterns: string[]): AsyncIterable<{ channel: string; pattern: string; message: string }>;
  xadd(key: string, id: string, fields: [string, string][], options?: { maxLen?: i64 }): Promise<string>;
  xread(streams: [string, string][], options?: { count?: i64; block?: Duration }): Promise<StreamEntries>;
  xreadgroup(group: string, consumer: string, streams: [string, string][], options?: { count?: i64; block?: Duration }): Promise<StreamEntries>;
  xack(key: string, group: string, ...ids: string[]): Promise<i64>;
  eval(script: string, keys: string[], args: string[]): Promise<RespValue>;
  script(source: string): RedisScript;
  pipeline(): RedisPipeline;
  multi(): RedisTransaction;
  watch(...keys: string[]): Promise<Redis>;
  command(args: (string | Bytes | i64)[]): Promise<RespValue>;
  ping(): Promise<string>;
  close(): Promise<void>;
}

export declare class RedisScript {
  run(keys: string[], args: string[]): Promise<RespValue>;
}

export declare class RedisPipeline {
  exec(): Promise<RespValue[]>;
}

export declare class RedisTransaction {
  exec(): Promise<RespValue[] | null>;
}

export declare const redis: {
  channels<T>(client: Redis): ChannelBackend<T>;
  connect(url?: string, options?: { tls?: TlsClientOptions; poolSize?: i32; database?: i32; username?: string; password?: string; sentinel?: { master: string; nodes: string[] }; cluster?: boolean }): Redis;
};

// What the contracts name and do not declare.

export type RespValue = null | string | i64 | f64 | boolean | Bytes | RespValue[];
export interface StreamEntry { readonly id: string; readonly fields: [string, string][] }
export type StreamEntries = { readonly stream: string; readonly entries: StreamEntry[] }[];
