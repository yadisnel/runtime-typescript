import type { Ctx } from "rt:http";

import { openLink } from "../../../server/links.tsx";

const SEE_OTHER = 303;

/** Where the link of an email takes the person. Their second factor comes next, in their account. */
export async function GET(ctx: Ctx): Promise<Response> {
  const { token = "" } = ctx.query<{ token?: string }>();
  const page = await openLink(ctx, token);
  return ctx.redirect(page ?? "/account/link?end=old", SEE_OTHER);
}
