import type { Ctx } from "rt:http";
import { entryOf } from "../../../lib/entries.ts";

export async function GET(ctx: Ctx<{ id: string }>): Promise<Response> {
  const { id } = ctx.params;
  const entry = await entryOf(id);
  if (!entry) {
    return ctx.json({ error: "There is no such entry" }, { status: 404 });
  }
  return ctx.json(entry);
}
