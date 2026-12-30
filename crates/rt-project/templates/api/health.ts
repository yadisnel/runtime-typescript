import type { Ctx } from "rt:http";
import { sql } from "rt:sql";

import "../../config.ts";

/** Fails when the database does not answer. */
export async function GET(ctx: Ctx): Promise<Response> {
  await sql`select 1`.exec();
  return ctx.json({ ok: true });
}
