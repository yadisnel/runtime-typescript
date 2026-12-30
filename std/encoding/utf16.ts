// UTF-16 without a byte order mark, which is a character as any other here.

import { type Bytes, bytesOver, partOfAny, zeros } from "../bytes/bytes.ts";
import { bytesRead, bytesWrite, wholeOf, wrapped } from "../bytes/native.ts";
import { malformed } from "./errors.ts";

type Order = "le" | "be";

/**
 * The code units of a text, two bytes each. A surrogate without its pair is written as it is.
 * @example
 * ```ts
 * console.log(utf16.encode("hi").toHex()); // 68006900
 * ```
 */
export function encode(s: string, order: Order = "le"): Bytes {
  const length = wholeOf(s.length) * 2;
  const bytes = zeros(length);
  let place: i64 = 0;
  for (let at = 0; at < s.length; at += 1) {
    const unit = wrapped<i64, u32>(wholeOf(s.charCodeAt(at)));
    if (order === "be") {
      bytesWrite<4, u32>(bytes, place, unit, true);
    } else {
      bytesWrite<4, u32>(bytes, place, unit, false);
    }
    place += 2;
  }
  return bytesOver({ bytes, start: 0, length });
}

/**
 * The text of some bytes in UTF-16.
 * @example
 * ```ts
 * console.log(utf16.decode(new Uint8Array([104, 0, 105, 0]))); // hi
 * ```
 */
export function decode(b: Bytes | Uint8Array, order: Order = "le"): string {
  const { bytes, start, length } = partOfAny(b);
  if (length % 2 !== 0) {
    throw malformed(`The ${length} bytes are not of whole characters`, "ERR_UTF16");
  }
  let text = "";
  for (let at: i64 = 0; at < length; at += 2) {
    const place = start + at;
    text += String.fromCharCode(
      order === "be"
        ? bytesRead<4, u32>(bytes, place, true)
        : bytesRead<4, u32>(bytes, place, false),
    );
  }
  return text;
}
