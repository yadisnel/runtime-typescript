import type { Ctx } from "rt:http";

import { type Filter, search } from "../../books.ts";

export function GET(ctx: Ctx): Response {
  return ctx.json(search(ctx.query<Filter>()));
}
