import type { Ctx } from "rt:http";

import { cancel } from "../../../../server/tokens.ts";

const DONE = 204;

export async function DELETE(ctx: Ctx): Promise<Response> {
  await cancel(ctx);
  return ctx.status(DONE);
}
