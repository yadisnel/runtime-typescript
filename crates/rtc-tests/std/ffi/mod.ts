// The exports of `rt:ffi` as its contract declares them.

import type { Bytes, Reader, Writer } from "rt:bytes";

export { Bytes, Reader, Writer } from "rt:bytes";

/** The bytes of the runtime, which only `ffiGiven` takes. */
export interface Handle { readonly kind: "bytes" }

export declare function ffiGiven(bytes: Handle): Bytes;

export declare function ffiSettled(job: i64): Promise<Bytes>;

export declare function ffiPutCount<T>(to: Writer, values: readonly T[]): void;

export declare function ffiCount(from: Reader): i64;

export declare function ffiPutText(to: Writer, text: string): void;

export declare function ffiPutBytes(to: Writer, bytes: Bytes | Uint8Array): void;

export declare function ffiNoVariant(variant: u32): Error;
