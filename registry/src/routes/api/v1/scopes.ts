import type { Ctx } from "rt:http";

import { proved } from "../../../server/accounts.ts";
import { create } from "../../../server/scopes.ts";

const CREATED = 201;

export async function POST(ctx: Ctx): Promise<Response> {
  const { id } = await proved(ctx);
  const { name } = await ctx.body<{ name: string }>();
  await create(name, id);
  return ctx.json({ name }, { status: CREATED });
}
