// Records that a browser keeps and cannot read: the sessions and the sign-ins on their way (047).

import { Bytes } from "../bytes/bytes.ts";
import { open, seal } from "../crypto/aead.ts";
import { CryptoError } from "../crypto/errors.ts";
import { hkdf } from "../crypto/kdf.ts";
import { type Secret, secretBytes } from "./signed.ts";

const KEY_LENGTH: i32 = 32;

/** What seals the records of one use: a key of each secret, of which the first seals and all open. */
export class Sealer {
  readonly #keys: readonly Bytes[];
  readonly #use: Bytes;

  /** `use` keeps apart what is sealed for one thing and for another with the same secret. */
  constructor(secrets: readonly Secret[], use: string) {
    if (secrets.length === 0) {
      throw new CryptoError("there is no secret", "ERR_CRYPTO_KEY");
    }
    this.#keys = secrets.map((secret) =>
      hkdf("sha256", secretBytes(secret), Bytes.empty(), `rt:auth ${use}`, KEY_LENGTH));
    this.#use = Bytes.from(use);
  }

  seal(text: string): string {
    const [key] = this.#keys;
    if (key === undefined) {
      throw new CryptoError("there is no secret", "ERR_CRYPTO_KEY");
    }
    return seal(key, text, this.#use);
  }

  /** The text of `sealed`, and whether an old secret sealed it; null when none did. */
  open(sealed: string): { text: string; isOld: boolean } | null {
    for (const [at, key] of this.#keys.entries()) {
      const bytes = opened(key, sealed, this.#use);
      if (bytes !== null) {
        return { text: bytes.toText(), isOld: at > 0 };
      }
    }
    return null;
  }
}

function opened(key: Bytes, sealed: string, use: Bytes): Bytes | null {
  try {
    return open(key, sealed, use);
  } catch (error) {
    if (error instanceof CryptoError && error.code === "ERR_CRYPTO_AUTH") {
      return null;
    }
    throw error;
  }
}
