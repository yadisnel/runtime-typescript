// Hexadecimal (RFC 4648, section 8).

import type { Bytes } from "../bytes/bytes.ts";
import { decoded, encoded, HEX, OTHER_ALPHABET } from "./coded.ts";

export function encode(data: Bytes | Uint8Array, upper: boolean = false): string {
  return encoded(HEX + (upper ? OTHER_ALPHABET : 0), data);
}

export function decode(s: string): Bytes {
  return decoded(HEX, s, "hexadecimal", "ERR_HEX");
}
