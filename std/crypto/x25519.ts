// `x25519` (046): a secret that two pairs of keys share.

import type { Bytes } from "../bytes/bytes.ts";
import { run } from "./call.ts";
import { X25519_AGREE, X25519_PUBLIC } from "./native.ts";
import { bytes as randomBytes } from "./random.ts";

const KEY_LENGTH = 32;

export function generate(): { publicKey: Bytes; secretKey: Bytes } {
  const secretKey = randomBytes(KEY_LENGTH);
  return { publicKey: run(X25519_PUBLIC, [secretKey]), secretKey };
}

/** The shared secret, which goes through `kdf.hkdf` before it is a key. */
export function agree(secretKey: Bytes, peerPublicKey: Bytes): Bytes {
  return run(X25519_AGREE, [secretKey, peerPublicKey]);
}
