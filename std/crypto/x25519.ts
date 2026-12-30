// `x25519` (046): a secret that two pairs of keys share.

import type { Bytes } from "../bytes/bytes.ts";
import { run } from "./call.ts";
import { X25519_AGREE, X25519_PUBLIC } from "./native.ts";
import { bytes as randomBytes } from "./random.ts";

const KEY_LENGTH = 32;

/**
 * A new pair of X25519 keys, to agree on a secret with somebody.
 * @example
 * ```ts
 * const { publicKey, secretKey } = x25519.generate();
 * console.log(publicKey.length); // 32
 * console.log(secretKey.length); // 32
 * ```
 */
export function generate(): { publicKey: Bytes; secretKey: Bytes } {
  const secretKey = randomBytes(KEY_LENGTH);
  return { publicKey: run(X25519_PUBLIC, [secretKey]), secretKey };
}

/**
 * The shared secret, which goes through `kdf.hkdf` before it is a key.
 * @example
 * ```ts
 * const ada = x25519.generate();
 * const grace = x25519.generate();
 * const secret = x25519.agree(ada.secretKey, grace.publicKey);
 * console.log(secret.equals(x25519.agree(grace.secretKey, ada.publicKey))); // true
 * ```
 */
export function agree(secretKey: Bytes, peerPublicKey: Bytes): Bytes {
  return run(X25519_AGREE, [secretKey, peerPublicKey]);
}
