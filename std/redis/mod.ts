// `rt:redis` (037): the client of Redis and Valkey.

export type { RedisPipeline, RedisTransaction } from "./batch.ts";
export type { RespValue } from "./calls.ts";
export type { Redis, RedisScript } from "./client.ts";
export { RedisError } from "./errors.ts";
export * as redis from "./connect.ts";
export type { StreamEntries, StreamEntry } from "./replies.ts";
