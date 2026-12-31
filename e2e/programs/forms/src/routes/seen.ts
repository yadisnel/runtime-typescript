import type { Ctx } from "rt:http";

/** What the page said last. */
let seen = "";

export function GET(): Response {
  return new Response(seen);
}

export async function POST(ctx: Ctx): Promise<Response> {
  seen = await ctx.req.text();
  return new Response(null, { status: 204 });
}
