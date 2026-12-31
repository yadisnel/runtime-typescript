import type { Ctx } from "rt:http";

/** Answers with what it gets. */
export async function POST(ctx: Ctx): Promise<Response> {
  return ctx.text(`${ctx.url.pathname}${ctx.url.search} ${await ctx.req.text()}`);
}
