// `rt:ffi` (060): what the modules that `rt check` writes for the crates of a project import. A program has no use for it.
// @internal

import { Bytes, bytesOver, partOfAny } from "../bytes/bytes.ts";
import { type Handle, wholeOf, wrapped } from "../bytes/native.ts";
import type { Reader } from "../bytes/reader.ts";
import type { Writer } from "../bytes/writer.ts";
import { bytesLength, ffiFinish, ffiWait } from "./native.ts";

export { Bytes, partOfAny as ffiPart } from "../bytes/bytes.ts";
export type { Handle } from "../bytes/native.ts";
export { Reader } from "../bytes/reader.ts";
export { Writer } from "../bytes/writer.ts";

/** The most parts that a list, a text or some bytes have. */
const MAX_COUNT: i64 = 4294967295;

/** The bytes that a shim gave, which nobody else has. */
export function ffiGiven(bytes: Handle): Bytes {
  return bytesOver({ bytes, start: 0, length: wholeOf(bytesLength(bytes)) });
}

/** The bytes that a job of a shim leaves. */
export async function ffiSettled(job: i64): Promise<Bytes> {
  await ffiWait(job);
  return ffiGiven(ffiFinish(job));
}

function putCount(to: Writer, count: i64): void {
  if (count > MAX_COUNT) {
    throw new RangeError("a value for a crate has a list or a text of 2^32 parts or more");
  }
  to.u32le(wrapped<i64, u32>(count));
}

/** Writes how many elements of `values` follow. */
export function ffiPutCount<T>(to: Writer, values: readonly T[]): void {
  putCount(to, wholeOf(values.length));
}

/** Reads how many parts follow. */
export function ffiCount(from: Reader): i64 {
  return from.u32le();
}

/** Writes a text with the length of its UTF-8 before it. */
export function ffiPutText(to: Writer, text: string): void {
  ffiPutBytes(to, Bytes.from(text));
}

export function ffiPutBytes(to: Writer, bytes: Bytes | Uint8Array): void {
  putCount(to, partOfAny(bytes).length);
  to.bytes(bytes);
}

/** The error of an enum with a variant that the program does not know. */
export function ffiNoVariant(variant: u32): Error {
  return new RangeError(`the crate gave a variant ${variant} that the program does not know`);
}
