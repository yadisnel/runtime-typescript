// `hash` (046): SHA-2 and BLAKE3.

import type { Bytes } from "../bytes/bytes.ts";
import { bytesNew, type Handle } from "../bytes/native.ts";
import { answerOf, type Data, partOf, run } from "./call.ts";
import { BLAKE3, cryptoHasherDigest, cryptoHasherNew, cryptoHasherUpdate, HASH } from "./native.ts";

/** The algorithms of `hash`. */
export type HashAlgorithm = "sha256" | "sha384" | "sha512" | "blake3";

/** The key and the length of a BLAKE3 hash. */
export interface Blake3Options {
  /** The 32 bytes of the keyed mode. */
  key?: Bytes;
  /** The bytes of the hash: 32 by default. */
  length?: i32;
}

const BLAKE3_LENGTH: i32 = 32;

function numberOf(algorithm: HashAlgorithm): i32 {
  switch (algorithm) {
    case "sha256":
      return 0;
    case "sha384":
      return 1;
    case "sha512":
      return 2;
    case "blake3":
      return 3;
  }
}

/**
 * The SHA-256 digest of some data: 32 bytes.
 * @example
 * ```ts
 * console.log(hash.sha256("hello").toHex().slice(0, 8)); // 2cf24dba
 * ```
 */
export function sha256(data: Data): Bytes {
  return run(HASH, [data], [numberOf("sha256")]);
}

/**
 * The SHA-384 digest of some data: 48 bytes.
 * @example
 * ```ts
 * console.log(hash.sha384("hello").length); // 48
 * ```
 */
export function sha384(data: Data): Bytes {
  return run(HASH, [data], [numberOf("sha384")]);
}

/**
 * The SHA-512 digest of some data: 64 bytes.
 * @example
 * ```ts
 * console.log(hash.sha512("hello").length); // 64
 * ```
 */
export function sha512(data: Data): Bytes {
  return run(HASH, [data], [numberOf("sha512")]);
}

/**
 * The BLAKE3 digest of some data.
 * @example
 * ```ts
 * console.log(hash.blake3("hello").length); // 32
 * ```
 */
export function blake3(data: Data, options: Blake3Options = {}): Bytes {
  const length = options.length ?? BLAKE3_LENGTH;
  const parts: Data[] = options.key === undefined ? [data] : [data, options.key];
  return run(BLAKE3, parts, [length]);
}

/**
 * A hash of data that comes in pieces.
 * @example
 * ```ts
 * const hasher = hash.stream("sha256");
 * hasher.update("hel").update("lo");
 * console.log(hasher.digest().equals(hash.sha256("hello"))); // true
 * ```
 */
export class Hasher {
  readonly #state: Handle;

  constructor(algorithm: HashAlgorithm) {
    this.#state = cryptoHasherNew<Handle>(numberOf(algorithm));
  }

  update(data: Data): this {
    const part = partOf(data);
    cryptoHasherUpdate(this.#state, part.bytes, part.start, part.start + part.length);
    return this;
  }

  /** The hash of the data so far. More data can come after it. */
  digest(): Bytes {
    const out = bytesNew(0);
    cryptoHasherDigest(this.#state, out);
    return answerOf(out);
  }
}

/**
 * A digest of data that you give by parts.
 * @example
 * ```ts
 * const hasher = hash.stream("sha512");
 * hasher.update("hello");
 * console.log(hasher.digest().length); // 64
 * ```
 */
export function stream(algorithm: HashAlgorithm): Hasher {
  return new Hasher(algorithm);
}
