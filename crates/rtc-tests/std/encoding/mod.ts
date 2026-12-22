// The exports of `rt:encoding` as its contracts declare them, for the programs of the suites until `std/encoding` exists.

import type { Bytes } from "rt:bytes";

export declare const base64: {
  encode(data: Bytes | Uint8Array | string, options?: { url?: boolean; pad?: boolean }): string;
  decode(s: string, options?: { url?: boolean; strict?: boolean }): Bytes;
};

export declare const base32: {
  encode(data: Bytes | Uint8Array, options?: { pad?: boolean; alphabet?: "rfc4648" | "crockford" }): string;
  decode(s: string, options?: { alphabet?: "rfc4648" | "crockford" }): Bytes;
};

export declare const hex: {
  encode(data: Bytes | Uint8Array, upper?: boolean): string;
  decode(s: string): Bytes;
};

export declare const url: {
  encodeComponent(s: string): string;
  decodeComponent(s: string): string;
  encodeForm(pairs: Iterable<readonly [string, string]>): string;
  decodeForm(s: string): [string, string][];
};

export declare const csv: {
  parse<T>(text: string | Bytes, options?: CsvOptions<T>): T[];
  stringify<T>(rows: Iterable<T>, options?: CsvOptions<T>): string;
  reader<T>(source: ReadableStream<Uint8Array>, options?: CsvOptions<T>): AsyncIterable<T>;
  writer<T>(options?: CsvOptions<T>): TransformStream<T, Uint8Array>;
};

export declare const msgpack: {
  encode<T>(value: T): Bytes;
  decode<T>(data: Bytes | Uint8Array): T;
};

export declare const protobuf: {
  schema<M>(protoSource: string): ProtoSchema<M>;
  encode<M>(schema: ProtoSchema<M>, message: M): Bytes;
  decode<M>(schema: ProtoSchema<M>, data: Bytes | Uint8Array): M;
};

export declare const utf16: {
  encode(s: string, order?: "le" | "be"): Bytes;
  decode(b: Bytes | Uint8Array, order?: "le" | "be"): string;
};

// What the contracts name and do not declare.

export interface CsvOptions<T> { header?: boolean; delimiter?: string; columns?: (keyof T & string)[] }
export interface ProtoSchema<M> { readonly source: string; readonly message?: M }
