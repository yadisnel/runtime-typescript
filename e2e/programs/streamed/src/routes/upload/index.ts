import type { Ctx } from "rt:http";

import { pack } from "../../pack.ts";

export async function POST(ctx: Ctx): Promise<Response> {
  const { body } = ctx.req;
  const length = body === null ? 0 : await pack(body, ctx.url.searchParams.get("path") ?? "");
  return ctx.text(`${length}`);
}
