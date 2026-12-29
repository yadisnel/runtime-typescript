import type { Ctx } from "rt:http";

import { world } from "../worlds.ts";

export async function GET(ctx: Ctx): Promise<Response> {
  return ctx.json(await world());
}
