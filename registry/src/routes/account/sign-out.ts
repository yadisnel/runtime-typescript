import type { Ctx } from "rt:http";

import { signOut } from "../../server/accounts.ts";

const SEE_OTHER = 303;

export async function POST(ctx: Ctx): Promise<Response> {
  await signOut(ctx);
  return ctx.redirect("/", SEE_OTHER);
}
