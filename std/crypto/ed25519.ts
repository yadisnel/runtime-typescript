// `sign.ed25519` (046).

import type { Bytes } from "../bytes/bytes.ts";
import { check, run } from "./call.ts";
import { ED25519_PUBLIC, ED25519_SIGN, ED25519_VERIFY } from "./native.ts";
import { bytes as randomBytes } from "./random.ts";

const KEY_LENGTH = 32;

export function generate(): { publicKey: Bytes; secretKey: Bytes } {
  const secretKey = randomBytes(KEY_LENGTH);
  return { publicKey: run(ED25519_PUBLIC, [secretKey]), secretKey };
}

export function sign(secretKey: Bytes, message: Bytes | string): Bytes {
  return run(ED25519_SIGN, [secretKey, message]);
}

export function verify(publicKey: Bytes, message: Bytes | string, signature: Bytes): boolean {
  return check(ED25519_VERIFY, [publicKey, message, signature]);
}
