// `hash` (046): SHA-2 and BLAKE3.

import type { Bytes } from "../bytes/bytes.ts";
import { bytesNew, type Handle } from "../bytes/native.ts";
import { answerOf, type Data, partOf, run } from "./call.ts";
import { BLAKE3, cryptoHasherDigest, cryptoHasherNew, cryptoHasherUpdate, HASH } from "./native.ts";

export type HashAlgorithm = "sha256" | "sha384" | "sha512" | "blake3";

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

export function sha256(data: Data): Bytes {
  return run(HASH, [data], [numberOf("sha256")]);
}

export function sha384(data: Data): Bytes {
  return run(HASH, [data], [numberOf("sha384")]);
}

export function sha512(data: Data): Bytes {
  return run(HASH, [data], [numberOf("sha512")]);
}

export function blake3(data: Data, options: Blake3Options = {}): Bytes {
  const length = options.length ?? BLAKE3_LENGTH;
  const parts: Data[] = options.key === undefined ? [data] : [data, options.key];
  return run(BLAKE3, parts, [length]);
}

/** A hash of data that comes in pieces. */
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

export function stream(algorithm: HashAlgorithm): Hasher {
  return new Hasher(algorithm);
}
