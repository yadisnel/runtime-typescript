// What keeps other sites from calling an action with the cookies of a person (044 FR-006): a token in a cookie that the
// request has to repeat, which another site cannot read, and the site that the browser says it comes from.
import { constantTimeEquals } from "../../bytes/bytes.ts";
import { token as randomToken } from "../../crypto/random.ts";
import type { Ctx } from "../../web/context.ts";
import { FnError } from "./error.ts";

const COOKIE = "__Host-rt-csrf";
export const CSRF_FIELD = "rt-csrf";
export const CSRF_HEADER = "x-rt-csrf";
const FORBIDDEN = 403;
/** What `randomToken` gives: 32 bytes in base64url. */
const TOKEN = /^[\w-]{43}$/;

function refused(message: string): FnError {
  return new FnError(FORBIDDEN, "ERR_CSRF", message);
}

/** The token of the browser of `ctx`. One that has none gets it with the answer. */
export function csrfToken(ctx: Ctx): string {
  const known = ctx.cookies.get(COOKIE);
  if (known !== undefined && TOKEN.test(known)) {
    return known;
  }
  const token = randomToken();
  // The client runtime reads it, to send it in a header.
  ctx.cookies.set(COOKIE, token, { httpOnly: false });
  return token;
}

function hostOf(origin: string): string | undefined {
  return URL.canParse(origin) ? new URL(origin).host : undefined;
}

/** Refuses a request that comes from another site. */
export function checkOrigin(ctx: Ctx): void {
  const origin = ctx.headers.get("origin");
  // A proxy may take the TLS off, so the scheme says nothing.
  const isOwn = origin === null
    ? (ctx.headers.get("sec-fetch-site") ?? "same-origin") === "same-origin"
    : hostOf(origin) === ctx.url.host;
  if (!isOwn) {
    throw refused("The request comes from another site");
  }
}

/** Refuses a request whose token, `given`, is not the one of its cookie. */
export function checkToken(ctx: Ctx, given: string | undefined): void {
  const known = ctx.cookies.get(COOKIE);
  if (known === undefined || !TOKEN.test(known) || given === undefined) {
    throw refused("The request has no CSRF token");
  }
  const encoder = new TextEncoder();
  if (!constantTimeEquals(encoder.encode(known), encoder.encode(given))) {
    throw refused("The CSRF token is not the one of the cookie");
  }
}
