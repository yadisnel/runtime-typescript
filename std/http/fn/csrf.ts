// What keeps other sites from calling an action with the cookies of a person (044 FR-006): a token in a cookie that the
// request has to repeat, which another site cannot read, and the site that the browser says it comes from.
import { constantTimeEquals } from "../../bytes/bytes.ts";
import { token as randomToken } from "../../crypto/random.ts";
import type { Ctx } from "../../web/context.ts";
import { serializeCookie } from "../../web/cookies.ts";
import { comesFromHere } from "../../web/origin.ts";
import { FnError } from "./error.ts";

const COOKIE = "__Host-rt-csrf";
export const CSRF_FIELD = "rt-csrf";
export const CSRF_HEADER = "x-rt-csrf";
const FORBIDDEN = 403;
/** The client runtime reads it, to send it in a header. */
const OPTIONS = { httpOnly: false };
/** What `randomToken` gives: 32 bytes in base64url. */
const TOKEN = /^[\w-]{43}$/;

function refused(message: string): FnError {
  return new FnError(FORBIDDEN, "ERR_CSRF", message);
}

function knownToken(ctx: Ctx): string | undefined {
  const known = ctx.cookies.get(COOKIE);
  return known !== undefined && TOKEN.test(known) ? known : undefined;
}

/**
 * The token of the browser of `ctx`. One that has none gets it with the answer.
 * @example
 * ```ts
 * function hidden(ctx: Ctx): string {
 *   return `<input type="hidden" name="csrf" value="${csrfToken(ctx)}">`;
 * }
 * ```
 */
export function csrfToken(ctx: Ctx): string {
  const known = knownToken(ctx);
  if (known !== undefined) {
    return known;
  }
  const token = randomToken();
  ctx.cookies.set(COOKIE, token, OPTIONS);
  return token;
}

/** What a form of a page needs. */
interface FormToken {
  readonly token: string;
  /** What gives the token to a browser without one when the headers of the answer have gone. */
  readonly script: string | undefined;
}

/** The token for a form of the page of `ctx`, whose headers have gone when `hasBegun`. */
export function formToken(ctx: Ctx, hasBegun: boolean): FormToken {
  const isLate = hasBegun && knownToken(ctx) === undefined;
  const token = csrfToken(ctx);
  const cookie = serializeCookie(COOKIE, token, OPTIONS);
  return { token, script: isLate ? `document.cookie=${JSON.stringify(cookie)}` : undefined };
}

/** Refuses a request that comes from another site. */
export function checkOrigin(ctx: Ctx): void {
  if (!comesFromHere(ctx)) {
    throw refused("The request comes from another site");
  }
}

/** Refuses a request whose token, `given`, is not the one of its cookie. */
export function checkToken(ctx: Ctx, given: string | undefined): void {
  const known = knownToken(ctx);
  if (known === undefined || given === undefined) {
    throw refused("The request has no CSRF token");
  }
  const encoder = new TextEncoder();
  if (!constantTimeEquals(encoder.encode(known), encoder.encode(given))) {
    throw refused("The CSRF token is not the one of the cookie");
  }
}
