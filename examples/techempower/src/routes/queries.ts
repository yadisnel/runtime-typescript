import type { Ctx } from "rt:http";

import { countOf, worlds } from "../worlds.ts";

export async function GET(ctx: Ctx): Promise<Response> {
  return ctx.json(await worlds(countOf(ctx.url.searchParams.get("queries"))));
}
