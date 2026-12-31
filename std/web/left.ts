// Why nobody waits for a request any more. The numbers are those of `Left` in `crates/rt-abi`.
import type { Call } from "../lang/calls.ts";
import { DOMException } from "./dom_exception.ts";

export const LEFT_BY_CLIENT: i64 = 1;
const TIME: i64 = 2;
const END: i64 = 3;
const CLIENT_LEFT = "The client has left";

/** The error of the reason `left`; none for 0. */
export function leftError(left: i64): DOMException | undefined {
  if (left === LEFT_BY_CLIENT) {
    return new DOMException(CLIENT_LEFT, "AbortError");
  }
  if (left === TIME) {
    return new DOMException("The time of the request is over", "TimeoutError");
  }
  return left === END ? new DOMException("The request has ended", "AbortError") : undefined;
}

/** Whether `error` says that the client of a request has left, which is no failure of the program. */
export function isClientLeft(error: unknown): boolean {
  return error instanceof DOMException &&
    error.name === "AbortError" &&
    error.message === CLIENT_LEFT;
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
