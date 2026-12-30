// The exports of `rt:storage` as its contracts declare them, for the programs of the suites until `std/storage` exists.

import type { HashMap } from "rt:collections";
import type { Bytes } from "rt:bytes";
import type { Ctx } from "rt:http";
import type { Duration, Timestamp } from "rt:time";

export declare function imageRoute(options: { source: Bucket; widths?: i32[]; formats?: ("avif" | "webp" | "jpeg")[]; cacheDir?: string; maxBytes?: i64; allowRemote?: string[] }): (ctx: Ctx) => Promise<Response>;

export declare function localRoute(bucket: Bucket): (ctx: Ctx) => Promise<Response>;

export declare class StorageError extends Error { code: string }

export declare class Bucket {
  put(key: string, body: Bytes | Uint8Array | string | ReadableStream<Uint8Array>, options?: { contentType?: string; cacheControl?: string; metadata?: HashMap<string, string>; size?: i64 }): Promise<{ etag: string }>;
  get(key: string, options?: { range?: [i64, i64] }): Promise<StoredObject | null>;
  head(key: string): Promise<ObjectInfo | null>;
  delete(key: string): Promise<void>;
  deleteMany(keys: string[]): Promise<void>;
  list(options?: { prefix?: string; delimiter?: string }): AsyncIterable<ObjectInfo>;
  copy(from: string, to: string): Promise<void>;
  presignGet(key: string, expires: Duration): Promise<string>;
  presignPut(key: string, expires: Duration, options?: { contentType?: string; size?: i64 }): Promise<string>;
  presignPost(key: string, expires: Duration, conditions?: { maxSize?: i64; contentTypePrefix?: string }): Promise<{ url: string; fields: HashMap<string, string> }>;
}

export declare const storage: {
  s3(options: { bucket: string; region?: string; endpoint?: string; accessKeyId?: string; secretAccessKey?: string; sessionToken?: string; forcePathStyle?: boolean }): Bucket;
  local(dir: string, options?: { url?: string }): Bucket;
};

export declare const image: {
  transform(input: Bytes, options: { width?: i32; height?: i32; fit?: "cover" | "contain" | "inside"; format?: "avif" | "webp" | "jpeg" | "png"; quality?: i32 }): Promise<Bytes>;
  probe(input: Bytes): { format: string; width: i32; height: i32 } | null;
};

// What the contracts name and do not declare.

export interface ObjectInfo { readonly key: string; readonly size: i64; readonly etag: string; readonly lastModified: Timestamp | null; readonly contentType: string | null; readonly cacheControl: string | null; readonly metadata: HashMap<string, string>; readonly isPrefix: boolean }
export interface StoredObject extends ObjectInfo { readonly body: ReadableStream<Uint8Array>; bytes(): Promise<Bytes>; text(): Promise<string> }
