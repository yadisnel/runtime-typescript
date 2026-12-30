// `aead` (046): encryption that detects changes.

import type { Bytes } from "../bytes/bytes.ts";
import { type Data, numberIn, run } from "./call.ts";
import { AEAD_DECRYPT, AEAD_ENCRYPT, AEAD_OPEN, AEAD_SEAL } from "./native.ts";
import { bytes as randomBytes } from "./random.ts";

/** The ciphers of `aead`, which also detect a change in the text. */
export type AeadAlgorithm =
  | "aes-256-gcm"
  | "aes-128-gcm"
  | "chacha20-poly1305"
  | "xchacha20-poly1305";

/** The nonce and the data that go with an encrypted text. */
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

/**
 * Encrypts data with a key and a nonce, which you never use twice with the same key.
 * @example
 * ```ts
 * const key = random.bytes(32);
 * const { nonce, ciphertext } = aead.encrypt("aes-256-gcm", key, "hello");
 * const plain = aead.decrypt("aes-256-gcm", key, nonce, ciphertext);
 * console.log(plain.toText()); // hello
 * ```
 */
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

/**
 * Decrypts what `encrypt` made. Throws when the data or its tag were changed.
 * @example
 * ```ts
 * const key = random.bytes(32);
 * const { nonce, ciphertext } = aead.encrypt("chacha20-poly1305", key, "hello");
 * console.log(aead.decrypt("chacha20-poly1305", key, nonce, ciphertext).toText()); // hello
 * ```
 */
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

/**
 * A token with `plaintext`, that only `key` opens.
 * @example
 * ```ts
 * const key = random.bytes(32);
 * const token = aead.seal(key, "user 7");
 * console.log(aead.open(key, token).toText()); // user 7
 * ```
 */
export function seal(key: Bytes, plaintext: Bytes | string, aad?: Bytes): string {
  return run(AEAD_SEAL, [key, plaintext, aad ?? ""]).toText();
}

/**
 * Decrypts a text that `seal` made. Throws when it was changed or the key is another.
 * @example
 * ```ts
 * const key = random.bytes(32);
 * const token = aead.seal(key, "user 7");
 * console.log(aead.open(key, token).toText()); // user 7
 * ```
 */
export function open(key: Bytes, sealed: string, aad?: Bytes): Bytes {
  return run(AEAD_OPEN, [key, sealed, aad ?? ""]);
}
