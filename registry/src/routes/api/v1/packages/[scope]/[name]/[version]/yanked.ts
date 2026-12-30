import type { Ctx } from "rt:http";

import { type Place, yank } from "../../../../../../../server/publish.ts";
import { authorize, caller } from "../../../../../../../server/tokens.ts";

const DONE = 204;

/** Withdraws a version, or brings it back. */
export async function PUT(ctx: Ctx<Place>): Promise<Response> {
  const { params } = ctx;
  authorize(await caller(ctx), "yank", params.scope, params.name);
  const { yanked } = await ctx.body<{ yanked: boolean }>();
  await yank(params, yanked);
  return ctx.status(DONE);
}
