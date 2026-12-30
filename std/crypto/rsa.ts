// `sign.rsa` (046), with SHA-256.

import type { Bytes } from "../bytes/bytes.ts";
import { check, numberIn, run } from "./call.ts";
import { RSA_SIGN, RSA_VERIFY } from "./native.ts";

/** How RSA signs: PKCS #1 v1.5, or PSS. */
export type RsaScheme = "pkcs1-sha256" | "pss-sha256";

const SCHEMES: readonly RsaScheme[] = ["pkcs1-sha256", "pss-sha256"];

/**
 * Signs a message with an RSA key.
 * @example
 * ```ts
 * const pair = await keys.generateRsa(2048);
 * const signature = sign.rsa.sign("pss-sha256", pair.privateKeyPem, "message");
 * console.log(signature.length); // 256
 * ```
 */
export function sign(scheme: RsaScheme, privateKeyPem: string, message: Bytes | string): Bytes {
  return run(RSA_SIGN, [privateKeyPem, message], [numberIn(SCHEMES, scheme)]);
}

/**
 * Whether a signature is that of the message with the pair of this public key.
 * @example
 * ```ts
 * const pair = await keys.generateRsa(2048);
 * const signature = sign.rsa.sign("pss-sha256", pair.privateKeyPem, "message");
 * console.log(sign.rsa.verify("pss-sha256", pair.publicKeyPem, "message", signature)); // true
 * ```
 */
export function verify(
  scheme: RsaScheme,
  publicKeyPem: string,
  message: Bytes | string,
  signature: Bytes,
): boolean {
  return check(RSA_VERIFY, [publicKeyPem, message, signature], [numberIn(SCHEMES, scheme)]);
}
