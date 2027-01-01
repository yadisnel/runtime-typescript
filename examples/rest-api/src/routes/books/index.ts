import type { Ctx } from "rt:http";

import { type Filter, search } from "../../books.ts";

export async function GET(ctx: Ctx): Promise<Response> {
  return ctx.json(await search(ctx.query<Filter>()));
}
