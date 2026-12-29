// How the bytes of a program go in a call to the runtime, and come back.
import { ArrayBuffer } from "../lang/array_buffer.ts";
import type { Call } from "../lang/calls.ts";
import { Uint8Array } from "../lang/typed_arrays.ts";
import { wholeOf } from "./native.ts";

/** Runs an operation that never waits, and gives its number. */
export function done(call: Call): i64 {
  call.now();
  const number = call.numberAt(0);
  call.end();
  return number;
}

/** `call` with a copy of `bytes`. */
export function withBytes(call: Call, bytes: Uint8Array): Call {
  return call.bytes({
    bytes: ArrayBuffer.bytesOf$(bytes.buffer),
    start: wholeOf(bytes.byteOffset),
    length: wholeOf(bytes.length),
  });
}

/** The bytes of an answer that has `length`. */
export function bytesFrom(call: Call, length: i64): Uint8Array {
  return length === 0 ? new Uint8Array() : new Uint8Array(ArrayBuffer.withBytes$(call.bytesAt(0)));
}
