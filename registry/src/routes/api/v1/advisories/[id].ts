import type { Ctx } from "rt:http";

import { administrator } from "../../../../server/accounts.ts";
import { type AdvisoryChange, change } from "../../../../server/advisories.ts";

export async function PUT(ctx: Ctx<{ id: string }>): Promise<Response> {
  await administrator(ctx);
  return ctx.json(await change(ctx.params.id, await ctx.body<AdvisoryChange>()));
}
