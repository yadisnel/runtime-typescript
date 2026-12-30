// `rt:crypto` (046): cryptography for servers.

import { Bytes, constantTimeEquals } from "../bytes/bytes.ts";

export * as aead from "./aead.ts";
export { CryptoError } from "./errors.ts";
export type { Hasher } from "./hash.ts";
export * as hash from "./hash.ts";
export * as hmac from "./hmac.ts";
export * as kdf from "./kdf.ts";
export * as keys from "./keys.ts";
export * as random from "./random.ts";
export * as sign from "./sign.ts";
export * as x25519 from "./x25519.ts";

/**
 * Whether `a` and `b` have the same bytes, in a time that depends on their lengths only.
 * @example
 * ```ts
 * console.log(constantTimeEqual("a1b2", "a1b2")); // true
 * ```
 */
export function constantTimeEqual(a: Bytes | string, b: Bytes | string): boolean {
  return constantTimeEquals(
    typeof a === "string" ? Bytes.from(a) : a,
    typeof b === "string" ? Bytes.from(b) : b,
  );
}
