// `aead` (046): encryption that detects changes.

import type { Bytes } from "../bytes/bytes.ts";
import { type Data, numberIn, run } from "./call.ts";
import { AEAD_DECRYPT, AEAD_ENCRYPT, AEAD_OPEN, AEAD_SEAL } from "./native.ts";
import { bytes as randomBytes } from "./random.ts";

export type AeadAlgorithm =
  | "aes-256-gcm"
  | "aes-128-gcm"
  | "chacha20-poly1305"
  | "xchacha20-poly1305";

export interface EncryptOptions {
  /** Only for a protocol that says which it is: the same key and nonce never go with two messages. */
  nonce?: Bytes;
  /** What is not encrypted and has to be the same to decrypt. */
  aad?: Bytes;
}

const ALGORITHMS: readonly AeadAlgorithm[] = [
  "aes-256-gcm",
  "aes-128-gcm",
  "chacha20-poly1305",
  "xchacha20-poly1305",
];

export function encrypt(
  algorithm: AeadAlgorithm,
  key: Bytes,
  plaintext: Data,
  options: EncryptOptions = {},
): { nonce: Bytes; ciphertext: Bytes } {
  const nonce = options.nonce ?? randomBytes(algorithm === "xchacha20-poly1305" ? 24 : 12);
  const parts: Data[] = [key, nonce, plaintext, options.aad ?? ""];
  return { nonce, ciphertext: run(AEAD_ENCRYPT, parts, [numberIn(ALGORITHMS, algorithm)]) };
}

export function decrypt(
  algorithm: AeadAlgorithm,
  key: Bytes,
  nonce: Bytes,
  ciphertext: Bytes,
  aad?: Bytes,
): Bytes {
  const parts: Data[] = [key, nonce, ciphertext, aad ?? ""];
  return run(AEAD_DECRYPT, parts, [numberIn(ALGORITHMS, algorithm)]);
}

/** A token with `plaintext`, that only `key` opens. */
export function seal(key: Bytes, plaintext: Bytes | string, aad?: Bytes): string {
  return run(AEAD_SEAL, [key, plaintext, aad ?? ""]).toText();
}

export function open(key: Bytes, sealed: string, aad?: Bytes): Bytes {
  return run(AEAD_OPEN, [key, sealed, aad ?? ""]);
}
