// What the formats of RFC 4648 share (027 FR-002).

import type { Bytes } from "../bytes/bytes.ts";
import { bytesOver, partOfAny } from "../bytes/bytes.ts";
import { bytesNew, wholeOf } from "../bytes/native.ts";
import { type EncodingCode, malformed } from "./errors.ts";
import { bytesFromEncoded, bytesToEncoded } from "./native.ts";

export const BASE64: i32 = 0;
export const BASE32: i32 = 1;
export const HEX: i32 = 2;
/** The alphabet for URLs, that of Crockford or the upper case. */
export const OTHER_ALPHABET: i32 = 4;
/** The padding when it writes, and the strict rules when it reads. */
export const WHOLE: i32 = 8;

export function encoded(format: i32, data: Bytes | Uint8Array): string {
  const { bytes, start, length } = partOfAny(data);
  return bytesToEncoded(format, bytes, start, start + length);
}

/** The bytes of a text of the format `name`. */
export function decoded(format: i32, text: string, name: string, code: EncodingCode): Bytes {
  // No format has fewer characters than bytes.
  const bytes = bytesNew(wholeOf(text.length));
  const length = bytesFromEncoded(format, bytes, text);
  if (length < 0) {
    throw malformed(`Invalid ${name} at position ${-1 - length}`, code);
  }
  return bytesOver({ bytes, start: 0, length });
}
