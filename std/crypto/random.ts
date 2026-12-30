// `random` (046): what the kernel gives, through a buffer of the core.

import type { Bytes } from "../bytes/bytes.ts";
import { Reader } from "../bytes/reader.ts";
import { run } from "./call.ts";
import { RANDOM_BYTES, RANDOM_INT, RANDOM_TOKEN, RANDOM_UUID } from "./native.ts";

const TOKEN_LENGTH: i32 = 32;

/**
 * `n` random bytes, good for keys and tokens.
 * @example
 * ```ts
 * console.log(random.bytes(16).length); // 16
 * ```
 */
export function bytes(n: i32): Bytes {
  return run(RANDOM_BYTES, [], [n]);
}

/**
 * A number from `min` to the one before `max`, each as likely as the others.
 * @example
 * ```ts
 * const dice = random.int(1, 7);
 * console.log(dice >= 1 && dice <= 6); // true
 * ```
 */
export function int(min: i64, max: i64): i64 {
  return new Reader(run(RANDOM_INT, [], [min, max])).i64le();
}

/**
 * Random bytes in base64url.
 * @example
 * ```ts
 * console.log(random.token(32).length); // 43
 * ```
 */
export function token(bytes: i32 = TOKEN_LENGTH): string {
  return run(RANDOM_TOKEN, [], [bytes]).toText();
}

/**
 * A random UUID; those of version 7 start with the time and sort by it.
 * @example
 * ```ts
 * console.log(random.uuid(7).length); // 36
 * ```
 */
export function uuid(version: 4 | 7 = 4): string {
  return run(RANDOM_UUID, [], [version === 7 ? 7 : 4]).toText();
}
