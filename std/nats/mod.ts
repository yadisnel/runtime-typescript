// `rt:nats` (037): the client of NATS, with JetStream and its buckets.

export type { NatsClient } from "./client.ts";
export * as nats from "./connect.ts";
export { NatsError } from "./errors.ts";
export type { Consumer, ConsumerConfig, JetStream, StreamConfig, StreamInfo } from "./jetstream.ts";
export type { KvBucket, KvEntry } from "./kv.ts";
export type { JsMessage, NatsMessage } from "./message.ts";
