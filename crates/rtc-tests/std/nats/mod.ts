// The exports of `rt:nats` as its contracts declare them, for the programs of the suites until `std/nats` exists.

import type { Bytes } from "rt:bytes";
import type { ChannelBackend } from "rt:core";
import type { TlsClientOptions } from "rt:net";
import type { Duration } from "rt:time";

export declare class NatsClient {
  publish(subject: string, data: string | Bytes, options?: { headers?: Headers; reply?: string }): void;
  subscribe(subject: string, options?: { queue?: string; max?: i64 }): AsyncIterable<NatsMessage>;
  request(subject: string, data: string | Bytes, options?: { timeout?: Duration }): Promise<NatsMessage>;
  flush(): Promise<void>;
  drain(): Promise<void>;
  close(): Promise<void>;
  jetstream(): JetStream;
}

export declare class NatsMessage {
  subject: string; data: Bytes; headers: Headers; reply: string | null; text(): string;
  respond(data: string | Bytes): void;
  json<T>(): T;
}

export declare class JetStream {
  publish(subject: string, data: string | Bytes, options?: { msgId?: string; expect?: { lastSequence?: i64 } }): Promise<{ stream: string; seq: i64; duplicate: boolean }>;
  addStream(config: StreamConfig): Promise<StreamInfo>;
  consumer(stream: string, name: string, config?: ConsumerConfig): Promise<Consumer>;
  kv(bucket: string): Promise<KvBucket>;
}

export declare class Consumer {
  fetch(options?: { max?: i32; expires?: Duration }): AsyncIterable<JsMessage>;
  consume(): AsyncIterable<JsMessage>;
}

export declare class JsMessage {
  subject: string; data: Bytes; headers: Headers; seq: i64; deliveries: i64; text(): string; json<T>(): T;
  ack(): void;
  nak(delay?: Duration): void;
  term(): void;
}

export declare class KvBucket {
  get(key: string): Promise<{ value: Bytes; revision: i64 } | null>;
  put(key: string, value: string | Bytes): Promise<i64>;
  create(key: string, value: string | Bytes): Promise<i64 | null>;
  update(key: string, value: string | Bytes, revision: i64): Promise<i64 | null>;
  delete(key: string): Promise<void>;
  watch(key?: string): AsyncIterable<KvEntry>;
}

export interface KvEntry { key: string; value: Bytes | null; revision: i64 }

export declare class NatsError extends Error { code: string }

export declare const nats: {
  channels<T>(client: NatsClient): ChannelBackend<T>;
  connect(servers: string | string[], options?: { name?: string; token?: string; user?: string; password?: string; nkey?: string; creds?: string; tls?: TlsClientOptions; reconnect?: boolean }): Promise<NatsClient>;
};

// What the contracts name and do not declare.

export interface StreamConfig { name: string; subjects: string[]; retention?: "limits" | "interest" | "workqueue"; storage?: "file" | "memory"; maxMessages?: i64; maxBytes?: i64; maxAge?: Duration; replicas?: i32; duplicateWindow?: Duration }
export interface StreamInfo { name: string; messages: i64; bytes: i64; firstSeq: i64; lastSeq: i64; consumers: i64 }
export interface ConsumerConfig { filterSubject?: string; deliver?: "all" | "last" | "new"; ackWait?: Duration; maxDeliver?: i64; maxAckPending?: i64 }
