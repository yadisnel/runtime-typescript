// `hmac` (046): message authentication with SHA-2.

import type { Bytes } from "../bytes/bytes.ts";
import { check, type Data, numberIn, run } from "./call.ts";
import { HMAC_SIGN, HMAC_VERIFY } from "./native.ts";

/** The hashes that an HMAC may use. */
export type HmacAlgorithm = "sha256" | "sha384" | "sha512";

const ALGORITHMS: readonly HmacAlgorithm[] = ["sha256", "sha384", "sha512"];

/**
 * The code that proves that some data comes from who has the key.
 * @example
 * ```ts
 * const key = random.bytes(32);
 * const mac = hmac.sign("sha256", key, "body");
 * console.log(mac.length); // 32
 * ```
 */
export function sign(algorithm: HmacAlgorithm, key: Bytes, data: Data): Bytes {
  return run(HMAC_SIGN, [key, data], [numberIn(ALGORITHMS, algorithm)]);
}

/**
 * Whether `mac` is the whole HMAC of `data`, compared in constant time.
 * @example
 * ```ts
 * const key = random.bytes(32);
 * const mac = hmac.sign("sha256", key, "body");
 * console.log(hmac.verify("sha256", key, "body", mac)); // true
 * console.log(hmac.verify("sha256", key, "other", mac)); // false
 * ```
 */
export function verify(algorithm: HmacAlgorithm, key: Bytes, data: Data, mac: Bytes): boolean {
  return check(HMAC_VERIFY, [key, data, mac], [numberIn(ALGORITHMS, algorithm)]);
}
