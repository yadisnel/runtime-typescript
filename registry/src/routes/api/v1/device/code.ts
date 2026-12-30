import type { Ctx } from "rt:http";

import { start } from "../../../../server/devices.ts";
import { NOT_STORED } from "../../../../server/problems.ts";

export async function POST(ctx: Ctx): Promise<Response> {
  await ctx.body<{ client_id: "rt" }>();
  return ctx.json(await start(), { headers: NOT_STORED });
}
