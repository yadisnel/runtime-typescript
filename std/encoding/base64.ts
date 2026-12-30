// Base64 (RFC 4648, sections 4 and 5).

import { Bytes } from "../bytes/bytes.ts";
import { BASE64, decoded, encoded, OTHER_ALPHABET, WHOLE } from "./coded.ts";

/**
 * The base64 of some bytes, or of the UTF-8 of a text. The alphabet for URLs has no padding unless `pad` asks for it.
 * @example
 * ```ts
 * console.log(base64.encode("hello")); // aGVsbG8=
 * console.log(base64.encode("hello", { url: true })); // aGVsbG8
 * ```
 */
export function encode(
  data: Bytes | Uint8Array | string,
  options: { url?: boolean; pad?: boolean } = {},
): string {
  const url = options.url ?? false;
  const format = BASE64 + (url ? OTHER_ALPHABET : 0) + (options.pad ?? !url ? WHOLE : 0);
  return encoded(format, typeof data === "string" ? Bytes.from(data) : data);
}

/**
 * The bytes of a text in Base64. Throws when it is malformed.
 * @example
 * ```ts
 * console.log(base64.decode("aGVsbG8=").toText()); // hello
 * ```
 */
export function decode(s: string, options: { url?: boolean; strict?: boolean } = {}): Bytes {
  const format = BASE64 + (options.url ? OTHER_ALPHABET : 0) + (options.strict ? WHOLE : 0);
  return decoded(format, s, "base64", "ERR_BASE64");
}
