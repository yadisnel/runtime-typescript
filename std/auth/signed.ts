// `signedCookie` (047): values that a browser keeps and cannot change.

import { Bytes } from "../bytes/bytes.ts";
import { CryptoError } from "../crypto/errors.ts";
import { sign as macOf, verify as isMacOf } from "../crypto/hmac.ts";
import { fromBase64Url } from "./encoding.ts";

export type Secret = string | Bytes;

/** The bytes of a secret, which has some. */
export function secretBytes(secret: Secret): Bytes {
  const bytes = typeof secret === "string" ? Bytes.from(secret) : secret;
  if (bytes.length === 0) {
    throw new CryptoError("the secret is empty", "ERR_CRYPTO_KEY");
  }
  return bytes;
}

/** `value`, a point and its HMAC-SHA256 in base64url. */
export function sign(value: string, secret: Secret): string {
  return `${value}.${macOf("sha256", secretBytes(secret), value).toBase64(true)}`;
}

/** The value of `signed` when one of the `secrets` signed it. */
export function unsign(signed: string, secrets: Secret[]): string | null {
  const at = signed.lastIndexOf(".");
  const mac = at < 0 ? null : fromBase64Url(signed.slice(at + 1));
  if (mac === null) {
    return null;
  }
  const value = signed.slice(0, at);
  let isSigned = false;
  // Every secret is tried, so the time does not say which one signed.
  for (const secret of secrets) {
    isSigned = isMacOf("sha256", secretBytes(secret), value, mac) || isSigned;
  }
  return isSigned ? value : null;
}
