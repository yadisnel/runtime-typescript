// `sign.ecdsa` (046), with the hash of the curve.

import type { Bytes } from "../bytes/bytes.ts";
import { check, numberIn, run } from "./call.ts";
import { ECDSA_SIGN, ECDSA_VERIFY } from "./native.ts";

export type Curve = "p256" | "p384";

export const CURVES: readonly Curve[] = ["p256", "p384"];

export function sign(curve: Curve, privateKeyPem: string, message: Bytes | string): Bytes {
  return run(ECDSA_SIGN, [privateKeyPem, message], [numberIn(CURVES, curve)]);
}

export function verify(
  curve: Curve,
  publicKeyPem: string,
  message: Bytes | string,
  signature: Bytes,
): boolean {
  return check(ECDSA_VERIFY, [publicKeyPem, message, signature], [numberIn(CURVES, curve)]);
}
