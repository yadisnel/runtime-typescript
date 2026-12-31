// What the conversions of `num.ts` read their integers with.

import { badRadix } from "../../num/errors.ts";
import { isInteger } from "../../num/parse.ts";

const MIN_RADIX = 2;
const MAX_RADIX = 36;
/** No integer type has more bits, so the digits after them change no answer. */
const TOO_LARGE = 1n << 64n;

/** `value` without its fraction, and 0 for what is not a finite number. */
export function wholeOf(value: number | bigint): bigint {
  if (typeof value === "bigint") {
    return value;
  }
  return Number.isFinite(value) ? BigInt(Math.trunc(value)) : 0n;
}

/** The integer that `text` is; `null` when it is not one, and one out of the range of every type when it is too large. */
export function integerIn(text: string, radix: number): bigint | null {
  if (radix < MIN_RADIX || radix > MAX_RADIX) {
    throw badRadix(radix);
  }
  if (!isInteger(text, radix)) {
    return null;
  }
  const isNegative = text.startsWith("-");
  const base = BigInt(radix);
  let total = 0n;
  for (let at = isNegative || text.startsWith("+") ? 1 : 0; at < text.length; at++) {
    total = total * base + BigInt(Number.parseInt(text.charAt(at), radix));
    if (total > TOO_LARGE) {
      break;
    }
  }
  return isNegative ? -total : total;
}
