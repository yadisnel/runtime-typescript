// `hmac` (046): message authentication with SHA-2.

import type { Bytes } from "../bytes/bytes.ts";
import { check, type Data, numberIn, run } from "./call.ts";
import { HMAC_SIGN, HMAC_VERIFY } from "./native.ts";

export type HmacAlgorithm = "sha256" | "sha384" | "sha512";

const ALGORITHMS: readonly HmacAlgorithm[] = ["sha256", "sha384", "sha512"];

export function sign(algorithm: HmacAlgorithm, key: Bytes, data: Data): Bytes {
  return run(HMAC_SIGN, [key, data], [numberIn(ALGORITHMS, algorithm)]);
}

/** Whether `mac` is the whole HMAC of `data`, compared in constant time. */
export function verify(algorithm: HmacAlgorithm, key: Bytes, data: Data, mac: Bytes): boolean {
  return check(HMAC_VERIFY, [key, data, mac], [numberIn(ALGORITHMS, algorithm)]);
}
