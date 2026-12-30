import type { Ctx } from "rt:http";
import type { i32 } from "rt:num";

import { search } from "../../../server/packages.ts";

export async function GET(ctx: Ctx): Promise<Response> {
  const { q = "", page = 1 } = ctx.query<{ q?: string; page?: i32 }>();
  return ctx.json(await search(q, page));
}
