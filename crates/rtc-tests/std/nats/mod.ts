// The exports of `rt:nats` as its contracts declare them, for the programs of the suites until `std/nats` exists.

import type { Bytes } from "rt:bytes";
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
  ack(): void;
  nak(delay?: Duration): void;
  term(): void;
}

export declare class KvBucket {
  get(key: string): Promise<{ value: Bytes; revision: i64 } | null>;
  put(key: string, value: string | Bytes): Promise<i64>;
  delete(key: string): Promise<void>;
  watch(key?: string): AsyncIterable<KvEntry>;
}

export declare const nats: {
  connect(servers: string | string[], options?: { name?: string; token?: string; user?: string; password?: string; nkey?: string; creds?: string; tls?: TlsClientOptions; reconnect?: boolean }): Promise<NatsClient>;
};

// What the contracts name and do not declare.

export interface StreamConfig { name: string; subjects: string[] }
export interface StreamInfo { readonly name: string; readonly messages: i64 }
export interface ConsumerConfig { filter?: string; ackWait?: Duration; maxDeliver?: i32 }
export interface KvEntry { readonly key: string; readonly value: Bytes; readonly revision: i64 }
