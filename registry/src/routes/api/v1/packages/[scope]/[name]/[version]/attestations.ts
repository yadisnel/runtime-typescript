import type { Ctx } from "rt:http";

import { attest, statementsOf } from "../../../../../../../server/attestations.server.ts";
import type { Place } from "../../../../../../../server/publish.ts";
import { authorize, caller } from "../../../../../../../server/tokens.ts";

const CREATED = 201;

export async function GET(ctx: Ctx<Place>): Promise<Response> {
  return ctx.json({ attestations: await statementsOf(ctx.params) });
}

export async function POST(ctx: Ctx<Place>): Promise<Response> {
  const { params } = ctx;
  const who = await caller(ctx);
  authorize(who, "publish", params.scope, params.name);
  return ctx.json(await attest(params, await ctx.req.text(), who), { status: CREATED });
}
