import type { Ctx } from "rt:http";

import { BOOKS } from "../../../books.ts";

export function GET(ctx: Ctx<{ author: string }, { reader: string }>): Response {
  const books = BOOKS.filter(({ author }) => author === ctx.params.author);
  return ctx.json({ reader: ctx.state.reader, books });
}
