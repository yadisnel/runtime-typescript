import type { Ctx } from "rt:http";

import { type Gated, githubClient, returnTo } from "../../../server/accounts.ts";

/** Sends the person to GitHub, to sign in. They come back to the page that asked for it. */
export async function GET(ctx: Ctx): Promise<Response> {
  const { page = "/account" } = ctx.query<{ page?: Gated }>();
  returnTo(ctx, page);
  return await githubClient().authorize(ctx);
}
