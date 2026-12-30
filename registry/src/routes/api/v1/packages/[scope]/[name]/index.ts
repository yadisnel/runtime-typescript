import type { Ctx } from "rt:http";

import { describe } from "../../../../../../server/packages.ts";

export async function GET(ctx: Ctx<{ scope: string; name: string }>): Promise<Response> {
  const { scope, name } = ctx.params;
  return ctx.json(await describe(scope, name));
}
