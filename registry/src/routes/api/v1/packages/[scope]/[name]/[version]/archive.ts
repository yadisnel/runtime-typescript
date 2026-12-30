import type { Ctx } from "rt:http";

import { archiveOf, sent } from "../../../../../../../server/packages.ts";
import type { Place } from "../../../../../../../server/publish.ts";

export async function GET(ctx: Ctx<Place>): Promise<Response> {
  return await sent(await archiveOf(ctx.params), "application/zstd");
}
