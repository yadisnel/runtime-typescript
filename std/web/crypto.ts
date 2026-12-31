// `crypto`: random values, and `crypto.subtle` in `subtle.ts`.
import { ArrayBuffer, type View } from "../lang/array_buffer.ts";
import { DataView } from "../lang/data_view.ts";
import { Float16Array, Float32Array, Float64Array, Uint8Array } from "../lang/typed_arrays.ts";
import { randomPart, uuid } from "./crypto_call.ts";
import { DOMException } from "./dom_exception.ts";
import { SubtleCrypto } from "./subtle.ts";

/** The most random bytes of a call. */
const MOST = 65_536;

function hasNoIntegers(array: View): boolean {
  return (
    !ArrayBuffer.isView(array) ||
    array instanceof DataView ||
    array instanceof Float16Array ||
    array instanceof Float32Array ||
    array instanceof Float64Array
  );
}

/**
 * The type of `crypto`.
 * @example
 * ```ts
 * const bytes = crypto.getRandomValues(new Uint8Array(16));
 * console.log(bytes.length); // 16
 * ```
 */
export class Crypto {
  readonly subtle: SubtleCrypto = new SubtleCrypto();

  get [Symbol.toStringTag](): string {
    return "Crypto";
  }

  getRandomValues<T extends View>(array: T): T {
    if (hasNoIntegers(array)) {
      throw new DOMException("The array has no integers", "TypeMismatchError");
    }
    const length = array.byteLength;
    if (length > MOST) {
      throw new DOMException(`${length} bytes are more than ${MOST}`, "QuotaExceededError");
    }
    if (length > 0) {
      const bytes = new Uint8Array(array.buffer, array.byteOffset, length);
      bytes.set(new Uint8Array(randomPart(length).toBuffer()));
    }
    return array;
  }

  randomUUID(): string {
    return uuid();
  }
}

/**
 * The Web Crypto API: random values and `subtle`.
 * @example
 * ```ts
 * console.log(crypto.randomUUID().length); // 36
 * ```
 */
export const crypto: Crypto = new Crypto();
