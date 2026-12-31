// Why nobody waits for a request any more. The numbers are those of `Left` in `crates/rt-abi`.
import type { Call } from "../lang/calls.ts";
import { DOMException } from "./dom_exception.ts";

export const LEFT_BY_CLIENT: i64 = 1;
const TIME: i64 = 2;
const END: i64 = 3;

/** The error of the reason `left`; none for 0. */
export function leftError(left: i64): DOMException | undefined {
  if (left === LEFT_BY_CLIENT) {
    return new DOMException("The client has left", "AbortError");
  }
  if (left === TIME) {
    return new DOMException("The time of the request is over", "TimeoutError");
  }
  return left === END ? new DOMException("The request has ended", "AbortError") : undefined;
}

/**
 * Throws the reason of a call that failed because nobody waits for its request, and ends the call. Its answer has the number
 * of the reason and no text, which every other failure has.
 */
export function throwIfLeft(call: Call): void {
  const error = call.textAt(0) === "" ? leftError(call.numberAt(0)) : undefined;
  if (error !== undefined) {
    call.end();
    throw error;
  }
}
