// `sign.rsa` (046), with SHA-256.

import type { Bytes } from "../bytes/bytes.ts";
import { check, numberIn, run } from "./call.ts";
import { RSA_SIGN, RSA_VERIFY } from "./native.ts";

export type RsaScheme = "pkcs1-sha256" | "pss-sha256";

const SCHEMES: readonly RsaScheme[] = ["pkcs1-sha256", "pss-sha256"];

export function sign(scheme: RsaScheme, privateKeyPem: string, message: Bytes | string): Bytes {
  return run(RSA_SIGN, [privateKeyPem, message], [numberIn(SCHEMES, scheme)]);
}

export function verify(
  scheme: RsaScheme,
  publicKeyPem: string,
  message: Bytes | string,
  signature: Bytes,
): boolean {
  return check(RSA_VERIFY, [publicKeyPem, message, signature], [numberIn(SCHEMES, scheme)]);
}
