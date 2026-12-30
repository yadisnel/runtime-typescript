// Hexadecimal (RFC 4648, section 8).

import type { Bytes } from "../bytes/bytes.ts";
import { decoded, encoded, HEX, OTHER_ALPHABET } from "./coded.ts";

/**
 * The bytes as hexadecimal digits, two for each one.
 * @example
 * ```ts
 * console.log(hex.encode(new Uint8Array([10, 255]))); // 0aff
 * ```
 */
export function encode(data: Bytes | Uint8Array, upper: boolean = false): string {
  return encoded(HEX + (upper ? OTHER_ALPHABET : 0), data);
}

/**
 * The bytes of a text of hexadecimal digits. Throws when it is malformed.
 * @example
 * ```ts
 * console.log(hex.decode("0aff").length); // 2
 * ```
 */
export function decode(s: string): Bytes {
  return decoded(HEX, s, "hexadecimal", "ERR_HEX");
}
