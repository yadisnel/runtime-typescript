// `sign.ecdsa` (046), with the hash of the curve.

import type { Bytes } from "../bytes/bytes.ts";
import { check, numberIn, run } from "./call.ts";
import { ECDSA_SIGN, ECDSA_VERIFY } from "./native.ts";

/** The curves of the ECDSA keys. */
export type Curve = "p256" | "p384";

/**
 * The curves that ECDSA has here.
 * @example
 * ```ts
 * console.log(sign.ecdsa.CURVES.includes("p256")); // true
 * ```
 */
export const CURVES: readonly Curve[] = ["p256", "p384"];

/**
 * Signs a message with an ECDSA key.
 * @example
 * ```ts
 * const pair = keys.generateEcdsa("p256");
 * const signature = sign.ecdsa.sign("p256", pair.privateKeyPem, "message");
 * console.log(sign.ecdsa.verify("p256", pair.publicKeyPem, "message", signature)); // true
 * ```
 */
export function sign(curve: Curve, privateKeyPem: string, message: Bytes | string): Bytes {
  return run(ECDSA_SIGN, [privateKeyPem, message], [numberIn(CURVES, curve)]);
}

/**
 * Whether a signature is that of the message with the pair of this public key.
 * @example
 * ```ts
 * const pair = keys.generateEcdsa("p384");
 * const signature = sign.ecdsa.sign("p384", pair.privateKeyPem, "message");
 * console.log(sign.ecdsa.verify("p384", pair.publicKeyPem, "other", signature)); // false
 * ```
 */
export function verify(
  curve: Curve,
  publicKeyPem: string,
  message: Bytes | string,
  signature: Bytes,
): boolean {
  return check(ECDSA_VERIFY, [publicKeyPem, message, signature], [numberIn(CURVES, curve)]);
}
