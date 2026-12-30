// The exports of `rt:core` as its contracts declare them, for the programs of the suites until `std/core` exists.

import type { Bytes } from "rt:bytes";
import type { HashMap, Vec } from "rt:collections";
import type { decimal } from "rt:num";

export declare function cores(): CoreId[];

export declare function coreId(): CoreId;

export declare function coreCount(): i32;

export declare function submitTo<T extends Sendable>(core: CoreId, f: () => T | Promise<T>): Promise<T>;

export declare function mapCores<T extends Sendable>(f: () => T | Promise<T>): Promise<T[]>;

export declare function local<T>(init: () => T): () => T;

export declare function channel<T extends Sendable>(name: string, options?: { backend?: "local" | ChannelBackend<T>; capacity?: i32 }): BroadcastChannel<T>;

export interface ChannelBackend<T> { publish(channel: string, message: T): Promise<void>; messages(channel: string): AsyncIterable<T> }

export type Sendable = primitive | string | Bytes | readonly Sendable[] | object | Map<Sendable, Sendable> | Set<Sendable> | Vec<Sendable> | HashMap<Sendable, Sendable> | Date | decimal;

export declare class BroadcastChannel<T> {
  private constructor();
  publish(message: T): Promise<void>;
  subscribe(handler: (message: T) => void | Promise<void>): Subscription;
  messages(): AsyncIterable<T>;
  close(): void;
}

export declare class Subscription {
  unsubscribe(): void;
}

// What the contracts name and do not declare.

export type CoreId = i32;
type primitive = null | undefined | boolean | i32 | i64 | u32 | u64 | f32 | f64;
