// `securityHeaders` of `rt:http` (033 FR-010): the headers that protect who reads the answers of a folder, where they are not
// those of the project. The server adds the rest of them to every answer.
import type { Duration } from "../time/duration.ts";
import { type Middleware, middleware } from "./middleware.ts";

/** What the server takes as a header that the answer does not want. */
const NONE = "";
const POLICY = "content-security-policy";
const FRAME = "x-frame-options";

/** What an option leaves out is as the project sets it, and `false` turns a protection off. */
export interface SecurityHeaderOptions {
  /** `Content-Security-Policy`, where `{nonce}` stands for the nonce of the request. */
  csp?: string | false;
  /** For how long a browser asks for the site only through TLS: `Strict-Transport-Security`. */
  hsts?: Duration | false;
  /** Which pages may have the answer in a frame: `X-Frame-Options`, and `frame-ancestors` in the policy of the server. */
  frame?: "deny" | "sameorigin" | false;
  /** `Referrer-Policy`. */
  referrerPolicy?: string | false;
  /** `Cross-Origin-Opener-Policy`. */
  openerPolicy?: string | false;
}

/** The headers that `options` give, the name and the value of each one. */
function headersOf(options: SecurityHeaderOptions): [string, string][] {
  const { csp, hsts, frame, referrerPolicy, openerPolicy } = options;
  const age = hsts === undefined || hsts === false
    ? hsts
    : `max-age=${Math.trunc(hsts.totalSeconds())}`;
  const all: [string, string | false | undefined][] = [
    [POLICY, csp],
    ["strict-transport-security", age],
    [FRAME, frame === undefined || frame === false ? frame : frame.toUpperCase()],
    ["referrer-policy", referrerPolicy],
    ["cross-origin-opener-policy", openerPolicy],
  ];
  const headers: [string, string][] = [];
  for (const [name, value] of all) {
    if (value !== undefined) {
      headers.push([name, value === false ? NONE : value]);
    }
  }
  return headers;
}

/**
 * Changes the headers that protect the answers of a folder. What a handler writes itself comes before.
 * @example
 * ```ts
 * export const embedded = securityHeaders({ frame: "sameorigin", referrerPolicy: "no-referrer" });
 * ```
 */
export function securityHeaders(options: SecurityHeaderOptions): Middleware {
  // A value that no header takes is an error here, and not in each request.
  const headers = [...new Headers(headersOf(options))];
  return middleware((ctx, next) => {
    for (const [name, value] of headers) {
      ctx.default$(name, value);
    }
    return next();
  });
}
