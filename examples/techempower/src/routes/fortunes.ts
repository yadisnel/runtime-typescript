import type { Ctx } from "rt:http";

import { db } from "../database.ts";
import { type Fortune, page } from "../fortunes.ts";

export async function GET(ctx: Ctx): Promise<Response> {
  return ctx.html(page(await db().sql<Fortune>`select id, message from fortune`));
}
