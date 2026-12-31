import type { Ctx } from "rt:http";

import { brief } from "../data.server.ts";

export async function GET(ctx: Ctx): Promise<Response> {
  return ctx.text(await brief());
}
