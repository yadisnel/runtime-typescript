import type { Ctx } from "rt:http";

import { long } from "../../data.server.ts";

export async function GET(ctx: Ctx<{ at: string }>): Promise<Response> {
  return ctx.text(await long(ctx.params.at));
}
