// `kdf` (046): keys from other keys and from passwords.

import type { Bytes } from "../bytes/bytes.ts";
import { numberIn, run, runApart } from "./call.ts";
import { ARGON2ID, HKDF, PBKDF2 } from "./native.ts";

/** The hashes that a key derivation may use. */
export type KdfHash = "sha256" | "sha512";

/** The work of Argon2: the memory, the passes and the lanes. */
export interface Argon2Options {
  memoryKiB?: i32;
  iterations?: i32;
  parallelism?: i32;
  /** The bytes of the key. */
  length?: i32;
}

const HASHES: readonly KdfHash[] = ["sha256", "sha512"];
// The second recommended option of RFC 9106, section 4.
const MEMORY_KIB: i32 = 65536;
const ITERATIONS: i32 = 3;
const PARALLELISM: i32 = 4;
const KEY_LENGTH: i32 = 32;

/**
 * Makes a key from another secret with HKDF. For a password, use `argon2id`.
 * @example
 * ```ts
 * const secret = random.bytes(32);
 * const key = kdf.hkdf("sha256", secret, random.bytes(16), "session keys", 32);
 * console.log(key.length); // 32
 * ```
 */
export function hkdf(
  hash: KdfHash,
  ikm: Bytes,
  salt: Bytes,
  info: Bytes | string,
  length: i32,
): Bytes {
  return run(HKDF, [ikm, salt, info], [numberIn(HASHES, hash), length]);
}

/**
 * Makes a key from a password with PBKDF2, when another system asks for it.
 * @example
 * ```ts
 * const key = await kdf.pbkdf2("sha256", "a password", random.bytes(16), 1_000, 32);
 * console.log(key.length); // 32
 * ```
 */
export function pbkdf2(
  hash: KdfHash,
  password: string | Bytes,
  salt: Bytes,
  iterations: i32,
  length: i32,
): Promise<Bytes> {
  return runApart(PBKDF2, [password, salt], [numberIn(HASHES, hash), iterations, length]);
}

/**
 * Makes a key from a password with Argon2id. To keep passwords, use `password` of `rt:auth`.
 * @example
 * ```ts
 * const key = await kdf.argon2id("a password", random.bytes(16));
 * console.log(key.length); // 32
 * ```
 */
export function argon2id(
  password: string | Bytes,
  salt: Bytes,
  options: Argon2Options = {},
): Promise<Bytes> {
  const memory = options.memoryKiB ?? MEMORY_KIB;
  const iterations = options.iterations ?? ITERATIONS;
  const parallelism = options.parallelism ?? PARALLELISM;
  const length = options.length ?? KEY_LENGTH;
  return runApart(ARGON2ID, [password, salt], [memory, iterations, parallelism, length]);
}
