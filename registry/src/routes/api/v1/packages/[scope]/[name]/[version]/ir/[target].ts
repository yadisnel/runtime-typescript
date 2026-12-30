import type { Ctx } from "rt:http";

import { irOf, sent } from "../../../../../../../../server/packages.ts";
import { notFound } from "../../../../../../../../server/problems.ts";
import type { Place } from "../../../../../../../../server/publish.ts";
import { isTarget } from "../../../../../../../../server/sandbox.ts";

export async function GET(ctx: Ctx<Place & { target: string }>): Promise<Response> {
  const { target, ...place } = ctx.params;
  const { toolchain } = ctx.query<{ toolchain: string }>();
  if (!isTarget(target)) {
    throw notFound(`the target \`${target}\``);
  }
  const found = await irOf(place, target, toolchain);
  const response = await sent(found, "application/zstd", true);
  response.headers.set("rt-signature", found.seal);
  return response;
}
