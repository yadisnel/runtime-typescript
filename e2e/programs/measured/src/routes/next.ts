import type { Ctx } from "rt:http";

/** Where somebody goes after a page: it measures nothing. */
export function GET(ctx: Ctx): Response {
  return ctx.text("next");
}
