import type { Ctx } from "rt:http";

import { search } from "../../../books.ts";

export async function GET(ctx: Ctx<{ author: string }, { reader: string }>): Promise<Response> {
  const books = await search({ author: ctx.params.author });
  return ctx.json({ reader: ctx.state.reader, books });
}
