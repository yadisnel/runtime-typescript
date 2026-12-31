// The exports of `rt:ws` as its contracts declare them, for the programs of the suites until `std/ws` exists.

import type { Bytes } from "rt:bytes";
import type { ChannelBackend } from "rt:core";
import type { Ctx } from "rt:http";
import type { TlsClientOptions } from "rt:net";
import type { Duration } from "rt:time";

export declare class ServerSocket<D = undefined> {
  private constructor();
  send(data: string | Bytes | Uint8Array): void;
  close(code?: i32, reason?: string): void;
  ping(data?: Bytes): void;
  readonly bufferedAmount: i64;
  readonly protocol: string;
  data: D;
  messages(): AsyncIterable<string | Bytes>;
  subscribe(topic: string): void;
  unsubscribe(topic: string): void;
}

export declare class ClientSocket {
  private constructor();
  send(data: string | Bytes | Uint8Array): Promise<void>;
  close(code?: i32, reason?: string): Promise<void>;
  readonly protocol: string;
}

export declare class WebSocket {
  constructor(url: string | URL, protocols?: string | string[]);
}

export interface TopicMessage {
  topic: string;
  data: string | Bytes;
}

export declare const ws: {
  upgrade<D = undefined>(ctx: Ctx, handlers: { open?: (s: ServerSocket<D>) => void; message?: (s: ServerSocket<D>, data: string | Bytes) => void | Promise<void>; close?: (s: ServerSocket<D>, code: i32, reason: string) => void; error?: (s: ServerSocket<D>, e: Error) => void }, options?: { protocols?: string[]; maxMessage?: i64; maxBuffered?: i64; idleTimeout?: Duration; compress?: boolean; origins?: string[]; data?: D }): Response;
  connect(url: string | URL, options?: { protocols?: string[]; headers?: HeadersInit; timeout?: Duration; maxMessage?: i64; compress?: boolean; tls?: Pick<TlsClientOptions, "ca" | "cert" | "crl" | "key">; signal?: AbortSignal }): Promise<ClientSocket>;
  publish(topic: string, data: string | Bytes): Promise<void>;
  share(backend: ChannelBackend<TopicMessage>): void;
};
