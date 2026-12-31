// The calls of `crypto` to the runtime. `crates/rt-std-crypto/src/subtle/mod.rs` says what each operation
// takes and gives.
import { ArrayBuffer, checkView, type View } from "../lang/array_buffer.ts";
import {
  bytesCopy,
  bytesLength,
  bytesLoad,
  bytesNew,
  bytesResize,
  type Handle,
} from "../lang/native.ts";
import { Uint8Array } from "../lang/typed_arrays.ts";
import { DOMException } from "./dom_exception.ts";
import { TextDecoder, TextEncoder } from "./encoding.ts";
import { cryptoRun, cryptoStart, wholeOf } from "./native.ts";

// The operations of `crates/rt-std-crypto/src/call.rs`.
const RANDOM_BYTES: i32 = 20;
const RANDOM_UUID: i32 = 23;
const SUBTLE: i32 = 30;

// Those of `subtle`.
export const DIGEST = 0;
export const HMAC_SIGN = 1;
export const HMAC_VERIFY = 2;
export const AES_ENCRYPT = 3;
export const AES_DECRYPT = 4;
export const SIGN = 5;
export const VERIFY = 6;
export const RSA_ENCRYPT = 7;
export const RSA_DECRYPT = 8;
export const HKDF = 9;
export const PBKDF2 = 10;
export const AGREE = 11;
export const GENERATE = 12;
export const IMPORT = 13;
export const EXPORT = 14;
export const IMPORT_FIELDS = 15;
export const EXPORT_FIELDS = 16;

/** The number of the error of a key that is malformed. */
const MALFORMED = 2;

/** Bytes, as Web Crypto takes them. */
export type BufferSource = ArrayBuffer | View;

/** Some bytes where they are. */
export class Part {
  constructor(readonly bytes: Handle, readonly start: number, readonly length: number) {}

  at(place: number): number {
    return bytesLoad<1, number>(this.bytes, this.start + place);
  }

  slice(start: number, length: number): Part {
    return new Part(this.bytes, this.start + start, length);
  }

  /** A copy that the program may keep. */
  toBuffer(): ArrayBuffer {
    const made = bytesNew(this.length);
    bytesResize(made, this.length);
    bytesCopy(made, 0, this.bytes, this.start, this.length);
    return ArrayBuffer.withBytes$(made);
  }

  toText(): string {
    return new TextDecoder().decode(this.toBuffer());
  }

  toBase64Url(): string {
    const view = new Uint8Array(this.toBuffer());
    return view.toBase64({ alphabet: "base64url", omitPadding: true });
  }
}

/** The bytes of `source`, which are not copied. */
export function partOf(source: BufferSource): Part {
  if (source instanceof ArrayBuffer) {
    return new Part(ArrayBuffer.bytesOf$(source), 0, source.byteLength);
  }
  checkView(source);
  const length = source.byteLength;
  return new Part(
    ArrayBuffer.bytesOf$(source.buffer),
    length === 0 ? 0 : source.byteOffset,
    length,
  );
}

export function partOfText(text: string): Part {
  return partOf(new TextEncoder().encode(text));
}

export function noBytes(): Part {
  return new Part(bytesNew(0), 0, 0);
}

/** The bytes of an answer, or its error. */
function answerOf(out: Handle): Part {
  const failure = bytesLoad<1, number>(out, 0);
  const answer = new Part(out, 1, bytesLength(out) - 1);
  if (failure !== 0) {
    throw new DOMException(answer.toText(), failure === MALFORMED ? "DataError" : "OperationError");
  }
  return answer;
}

/** The two ends of each of `parts`, and then the numbers. */
function placesOf(parts: readonly Part[], numbers: readonly number[]): i64[] {
  const places: i64[] = [];
  for (const { start, length } of parts) {
    places.push(wholeOf(start), wholeOf(start + length));
  }
  for (const number of numbers) {
    places.push(wholeOf(number));
  }
  return places;
}

function answered(operation: i32, parts: readonly Part[], numbers: readonly number[]): Part {
  const out = bytesNew(0);
  cryptoRun(operation, parts.map((part) => part.bytes), placesOf(parts, numbers), out);
  return answerOf(out);
}

/** The answer of an operation of `subtle`. */
export function run(operation: number, parts: readonly Part[], numbers: readonly number[]): Part {
  return answered(SUBTLE, parts, [operation, ...numbers]);
}

/** The answer of a slow operation, which runs on another thread. */
export async function runApart(
  operation: number,
  parts: readonly Part[],
  numbers: readonly number[],
): Promise<Part> {
  const out = bytesNew(0);
  await cryptoStart(
    SUBTLE,
    parts.map((part) => part.bytes),
    placesOf(parts, [operation, ...numbers]),
    out,
  );
  return answerOf(out);
}

/** The parts of an answer, each after its length in 4 bytes. */
export function fieldsOf(answer: Part): Part[] {
  const fields: Part[] = [];
  let place = 0;
  while (place < answer.length) {
    let length = 0;
    for (let at = 3; at >= 0; at -= 1) {
      length = length * 256 + answer.at(place + at);
    }
    fields.push(answer.slice(place + 4, length));
    place += 4 + length;
  }
  return fields;
}

export function randomPart(length: number): Part {
  return length === 0 ? noBytes() : answered(RANDOM_BYTES, [], [length]);
}

export function uuid(): string {
  return answered(RANDOM_UUID, [], [4]).toText();
}
