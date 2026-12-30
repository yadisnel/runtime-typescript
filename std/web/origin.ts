// Whether a request comes from a page of the program, for what a browser sends with cookies to any site.
import type { Ctx } from "./context.ts";

function hostOf(origin: string): string | undefined {
  return URL.canParse(origin) ? new URL(origin).host : undefined;
}

/** Whether the request of `ctx` is not from a page of another site. One without a browser says nothing of its site. */
export function comesFromHere(ctx: Ctx): boolean {
  const origin = ctx.headers.get("origin");
  // A proxy may take the TLS off, so the scheme says nothing.
  return origin === null
    ? (ctx.headers.get("sec-fetch-site") ?? "same-origin") === "same-origin"
    : hostOf(origin) === ctx.url.host;
}
