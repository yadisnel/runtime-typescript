import { type Ctx, csrfToken } from "rt:http";

import { write, writeFor, writeLater } from "../data.server.ts";

/** The URLs of the actions and the token of the browser, one in each line. */
export function GET(ctx: Ctx): Response {
  return ctx.text([write.url, writeFor.url, writeLater.url, csrfToken(ctx)].join("\n"));
}
