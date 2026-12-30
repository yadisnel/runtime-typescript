import type { Ctx } from "rt:http";

import { value } from "../../data.server.ts";

/** The text that the core of the request has. */
export async function GET(ctx: Ctx): Promise<Response> {
  return ctx.text(await value());
}
