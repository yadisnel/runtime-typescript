// `atob` and `btoa` (021 FR-006), whose binary text has a byte in each character.
import { DOMException } from "./dom_exception.ts";
import { base64Read, base64Write } from "./native.ts";

/** What the runtime gives for a text that it does not take. */
const REFUSED = "\u0100";

function invalid(message: string): DOMException {
  return new DOMException(message, "InvalidCharacterError");
}

/**
 * The bytes of a text in Base64, one in each character.
 * @example
 * ```ts
 * console.log(atob("aGk=")); // hi
 * ```
 */
export function atob(data: string): string {
  const text = base64Read(data);
  if (text === REFUSED) {
    throw invalid("The string to be decoded is not correctly encoded.");
  }
  return text;
}

/**
 * The Base64 of a text whose characters are bytes.
 * @example
 * ```ts
 * console.log(btoa("hi")); // aGk=
 * ```
 */
export function btoa(data: string): string {
  const text = base64Write(data);
  if (text === REFUSED) {
    throw invalid("Invalid character");
  }
  return text;
}
