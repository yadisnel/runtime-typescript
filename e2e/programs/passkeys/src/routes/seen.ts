import type { Ctx } from "rt:http";

import { told } from "../people.server.ts";

export function GET(ctx: Ctx): Response {
  return ctx.text(told());
}
