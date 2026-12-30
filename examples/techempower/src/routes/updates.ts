import type { Ctx } from "rt:http";

import { chance, countOf, save, worlds } from "../worlds.ts";

export async function GET(ctx: Ctx): Promise<Response> {
  const read = await worlds(countOf(ctx.url.searchParams.get("queries")));
  const changed = read.map(({ id }) => ({ id, randomNumber: chance() }));
  await save(changed);
  return ctx.json(changed);
}
