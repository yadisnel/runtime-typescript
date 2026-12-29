// Base32 (RFC 4648, section 6) and the alphabet of Crockford.

import type { Bytes } from "../bytes/bytes.ts";
import { BASE32, decoded, encoded, OTHER_ALPHABET, WHOLE } from "./coded.ts";

type Alphabet = "rfc4648" | "crockford";

function formatOf(alphabet: Alphabet | undefined): i32 {
  return BASE32 + (alphabet === "crockford" ? OTHER_ALPHABET : 0);
}

/** The base32 of some bytes, with its padding unless `pad` is `false`. The alphabet of Crockford has none. */
export function encode(
  data: Bytes | Uint8Array,
  options: { pad?: boolean; alphabet?: Alphabet } = {},
): string {
  return encoded(formatOf(options.alphabet) + (options.pad ?? true ? WHOLE : 0), data);
}

export function decode(s: string, options: { alphabet?: Alphabet } = {}): Bytes {
  return decoded(formatOf(options.alphabet), s, "base32", "ERR_BASE32");
}
