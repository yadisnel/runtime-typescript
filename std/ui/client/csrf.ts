// The token that an action asks for: the server compares the one of the cookie with the one that the request brings, which
// another site cannot read.
import { document } from "./dom.ts";

/** The field of a form with the token. */
export const CSRF_FIELD = "rt-csrf";
const COOKIE = "__Host-rt-csrf";
const KNOWN = /(?:^|; )__Host-rt-csrf=([^;]*)/;
const BYTES = 32;

/** The token of this browser. A page without forms does not bring one, so it is made here. */
export function token(): string {
  const known = KNOWN.exec(document.cookie)?.[1];
  if (known !== undefined) {
    return known;
  }
  const random = String.fromCharCode(...crypto.getRandomValues(new Uint8Array(BYTES)));
  const made = btoa(random).replaceAll("+", "-").replaceAll("/", "_").replaceAll("=", "");
  document.cookie = `${COOKIE}=${made}; Path=/; Secure; SameSite=Lax`;
  return made;
}
