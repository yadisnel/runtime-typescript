// `sign.ed25519` (046).

import type { Bytes } from "../bytes/bytes.ts";
import { check, run } from "./call.ts";
import { ED25519_PUBLIC, ED25519_SIGN, ED25519_VERIFY } from "./native.ts";
import { bytes as randomBytes } from "./random.ts";

const KEY_LENGTH = 32;

/**
 * A new pair of Ed25519 keys.
 * @example
 * ```ts
 * const { publicKey, secretKey } = sign.ed25519.generate();
 * const signature = sign.ed25519.sign(secretKey, "message");
 * console.log(sign.ed25519.verify(publicKey, "message", signature)); // true
 * ```
 */
export function generate(): { publicKey: Bytes; secretKey: Bytes } {
  const secretKey = randomBytes(KEY_LENGTH);
  return { publicKey: run(ED25519_PUBLIC, [secretKey]), secretKey };
}

/**
 * Signs a message with an Ed25519 key.
 * @example
 * ```ts
 * const { secretKey } = sign.ed25519.generate();
 * console.log(sign.ed25519.sign(secretKey, "message").length); // 64
 * ```
 */
export function sign(secretKey: Bytes, message: Bytes | string): Bytes {
  return run(ED25519_SIGN, [secretKey, message]);
}

/**
 * Whether a signature is that of the message with the pair of this public key.
 * @example
 * ```ts
 * const { publicKey, secretKey } = sign.ed25519.generate();
 * const signature = sign.ed25519.sign(secretKey, "message");
 * console.log(sign.ed25519.verify(publicKey, "other", signature)); // false
 * ```
 */
export function verify(publicKey: Bytes, message: Bytes | string, signature: Bytes): boolean {
  return check(ED25519_VERIFY, [publicKey, message, signature]);
}
