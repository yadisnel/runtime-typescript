/**
 * The error of every function of `rt:crypto`. No message has a part of a key.
 * @example
 * ```ts
 * const key = random.bytes(32);
 * try {
 *   aead.open(key, "not a token");
 * } catch (error) {
 *   console.log(error instanceof CryptoError); // true
 * }
 * ```
 */
export class CryptoError extends Error {
  override code: string;

  constructor(message: string, code: string) {
    super(message);
    this.name = "CryptoError";
    this.code = code;
  }
}

/** The error with the number that the runtime gives, from 1. */
export function errorOf(number: u8, message: string): CryptoError {
  switch (number) {
    case 1:
      return new CryptoError(message, "ERR_CRYPTO_AUTH");
    case 2:
      return new CryptoError(message, "ERR_CRYPTO_KEY");
    case 3:
      return new CryptoError(message, "ERR_CRYPTO_INPUT");
    default:
      return new CryptoError(message, "ERR_CRYPTO_RANDOM");
  }
}
