// What `rt:crypto` asks of the runtime (046). No program imports this file. The answer of an operation goes to `out`, an
// array of bytes: the number of the error, 0 for none, and then the bytes of the result or the text of the error.
import type { Handle } from "../bytes/native.ts";

// The operations: `crates/rt-std-crypto/src/call.rs` says what each one takes.
export const HASH: i32 = 0;
export const BLAKE3: i32 = 1;
export const HMAC_SIGN: i32 = 2;
export const HMAC_VERIFY: i32 = 3;
export const AEAD_ENCRYPT: i32 = 4;
export const AEAD_DECRYPT: i32 = 5;
export const AEAD_SEAL: i32 = 6;
export const AEAD_OPEN: i32 = 7;
export const ED25519_PUBLIC: i32 = 8;
export const ED25519_SIGN: i32 = 9;
export const ED25519_VERIFY: i32 = 10;
export const ECDSA_SIGN: i32 = 11;
export const ECDSA_VERIFY: i32 = 12;
export const RSA_SIGN: i32 = 13;
export const RSA_VERIFY: i32 = 14;
export const HKDF: i32 = 15;
export const PBKDF2: i32 = 16;
export const ARGON2ID: i32 = 17;
export const X25519_PUBLIC: i32 = 18;
export const X25519_AGREE: i32 = 19;
export const RANDOM_BYTES: i32 = 20;
export const RANDOM_INT: i32 = 21;
export const RANDOM_TOKEN: i32 = 22;
export const RANDOM_UUID: i32 = 23;
export const PARSE_PEM: i32 = 24;
export const GENERATE_ECDSA: i32 = 25;
export const GENERATE_RSA: i32 = 26;
// Those of `rt:auth`.
export const HMAC_SHA1: i32 = 27;
export const BCRYPT: i32 = 28;
export const SCRYPT: i32 = 29;
// 30 is that of `crypto.subtle`, in `std/web/crypto_call.ts`.
/** The random key of the process, the same on every core. */
export const PROCESS_KEY: i32 = 31;

/** How many bytes an array has. */
export declare function bytesLength(bytes: Handle): number;

/** Runs an operation. `places` has the two ends of each part of `parts`, and then the numbers. */
export declare function cryptoRun(
  operation: i32,
  parts: readonly Handle[],
  places: readonly i64[],
  out: Handle,
): void;
/** The same on another thread: `out` has the answer when the promise is settled. */
export declare function cryptoStart(
  operation: i32,
  parts: readonly Handle[],
  places: readonly i64[],
  out: Handle,
): Promise<void>;

/** A hash in progress, by the number of its algorithm: SHA-256, SHA-384, SHA-512 and BLAKE3. */
export declare function cryptoHasherNew<Made>(algorithm: i32): Made;
export declare function cryptoHasherUpdate(
  hasher: Handle,
  bytes: Handle,
  start: i64,
  end: i64,
): void;
/** Puts the hash of the data so far in `out`. */
export declare function cryptoHasherDigest(hasher: Handle, out: Handle): void;
