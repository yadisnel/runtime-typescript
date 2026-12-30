import type { Ctx } from "rt:http";

import { githubClient } from "../../../server/accounts.ts";

/** Sends the person to GitHub, to sign in. */
export async function GET(ctx: Ctx): Promise<Response> {
  return await githubClient().authorize(ctx);
}
