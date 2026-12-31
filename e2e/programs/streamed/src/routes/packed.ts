import type { Ctx } from "rt:http";

import { many } from "../many.ts";
import { pack } from "../pack.ts";

export async function GET(ctx: Ctx): Promise<Response> {
  return ctx.text(`${await pack(many(), ctx.url.searchParams.get("path") ?? "")}`);
}
